/*
 * Correctif pour WebKitGTK + webrtcbin (GStreamer 1.28) face à un SFU.
 *
 * En BUNDLE, les caps d'un pad source de webrtcbin sont construites d'après le
 * type de charge : toutes les voix Opus reçoivent l'`a-mid` et l'`a-msid` de la
 * première ligne audio. WebKit rattache alors chaque voix à la première piste
 * (« Calling setBin twice ») : les suivantes sont muettes.
 *
 * Ce module, chargé comme « tracer » GStreamer, réécrit les caps de chaque pad
 * avec les valeurs du transceiver réel de ce pad.
 *
 * Il évite aussi un interblocage : « close » attend la fin du thread de
 * webrtcbin, qui peut lui-même attendre le thread principal (réponse à un
 * getStats en vol, WebKit utilisant callOnMainThreadAndWait). La fermeture est
 * donc exécutée sur un thread à part ; WebKit en attend déjà le résultat de
 * façon asynchrone, par la promesse.
 */
#define GST_USE_UNSTABLE_API
#include <gst/gst.h>
#include <gst/webrtc/webrtc.h>
#include <stdio.h>

/* Trace d'une ligne par pad dans $BSMIDFIX_LOG (aucun jeton ni adresse). */
static void G_GNUC_PRINTF (1, 2)
trace (const char *format, ...)
{
  const char *path = g_getenv ("BSMIDFIX_LOG");
  FILE *file = path ? fopen (path, "a") : NULL;
  if (!file)
    return;
  va_list args;
  va_start (args, format);
  vfprintf (file, format, args);
  va_end (args);
  fputc ('\n', file);
  fclose (file);
}

typedef struct { GstTracer parent; } BsMidFix;
typedef struct { GstTracerClass parent_class; } BsMidFixClass;
G_DEFINE_TYPE (BsMidFix, bs_mid_fix, GST_TYPE_TRACER)

typedef struct { gchar *mid; gchar *msid; } Ids;

static void
ids_free (gpointer data)
{
  Ids *ids = data;
  g_free (ids->mid);
  g_free (ids->msid);
  g_free (ids);
}

static GstCaps *
relabel (GstCaps * caps, const Ids * ids)
{
  GstCaps *fixed = gst_caps_copy (caps);
  for (guint i = 0; i < gst_caps_get_size (fixed); i++) {
    GstStructure *s = gst_caps_get_structure (fixed, i);
    gst_structure_set (s, "a-mid", G_TYPE_STRING, ids->mid, NULL);
    if (ids->msid)
      gst_structure_set (s, "a-msid", G_TYPE_STRING, ids->msid, NULL);
  }
  return fixed;
}

/* Les caps repoussées plus tard sur le pad sont réécrites elles aussi. */
static GstPadProbeReturn
on_event (GstPad * pad, GstPadProbeInfo * info, gpointer data)
{
  GstEvent *event = GST_PAD_PROBE_INFO_EVENT (info);
  if (GST_EVENT_TYPE (event) == GST_EVENT_CAPS) {
    GstCaps *caps, *fixed;
    gst_event_parse_caps (event, &caps);
    fixed = relabel (caps, data);
    GstEvent *replacement = gst_event_new_caps (fixed);
    gst_event_set_seqnum (replacement, gst_event_get_seqnum (event));
    gst_caps_unref (fixed);
    gst_event_unref (event);
    GST_PAD_PROBE_INFO_DATA (info) = replacement;
  }
  return GST_PAD_PROBE_OK;
}

static void
on_pad_added (GstElement * webrtcbin, GstPad * pad, gpointer unused)
{
  GstWebRTCRTPTransceiver *transceiver = NULL;
  GstWebRTCSessionDescription *remote = NULL;
  gchar *mid = NULL;
  guint mline = G_MAXUINT;

  if (GST_PAD_DIRECTION (pad) != GST_PAD_SRC)
    return;
  g_object_get (pad, "transceiver", &transceiver, NULL);
  if (!transceiver) {
    trace ("%s: pas de transceiver", GST_PAD_NAME (pad));
    return;
  }
  g_object_get (transceiver, "mid", &mid, "mlineindex", &mline, NULL);
  g_object_get (webrtcbin, "remote-description", &remote, NULL);

  if (mid && remote && mline < gst_sdp_message_medias_len (remote->sdp)) {
    const GstSDPMedia *media = gst_sdp_message_get_media (remote->sdp, mline);
    Ids *ids = g_new0 (Ids, 1);
    ids->mid = g_strdup (mid);
    ids->msid = g_strdup (gst_sdp_media_get_attribute_val (media, "msid"));

    GstCaps *caps = gst_pad_get_current_caps (pad);
    const char *how = caps ? "current" : "query";
    if (!caps)
      caps = gst_pad_query_caps (pad, NULL);
    if (caps && !gst_caps_is_any (caps) && !gst_caps_is_empty (caps)) {
      const GstStructure *s = gst_caps_get_structure (caps, 0);
      guint ssrc = 0;
      gst_structure_get_uint (s, "ssrc", &ssrc);
      trace ("%s: %s/%s ssrc=%u caps=%s a-mid %s -> %s, msid %s",
          GST_PAD_NAME (pad), gst_structure_get_string (s, "media"),
          gst_structure_get_string (s, "encoding-name"), ssrc, how,
          gst_structure_get_string (s, "a-mid"), ids->mid,
          ids->msid ? ids->msid : "(absent)");
      GstCaps *fixed = relabel (caps, ids);
      GstEvent *event = gst_event_new_caps (fixed);
      gst_pad_store_sticky_event (pad, event);
      gst_event_unref (event);
      gst_caps_unref (fixed);
    }
    else
      trace ("%s: caps indisponibles, mid %s", GST_PAD_NAME (pad), ids->mid);
    if (caps)
      gst_caps_unref (caps);
    GST_INFO_OBJECT (pad, "pad relabelled with mid %s", ids->mid);
    gst_pad_add_probe (pad, GST_PAD_PROBE_TYPE_EVENT_DOWNSTREAM, on_event, ids,
        ids_free);
  } else {
    trace ("%s: ignoré (mid=%s, remote=%d, mline=%u)", GST_PAD_NAME (pad),
        mid ? mid : "(nul)", remote != NULL, mline);
  }

  if (remote)
    gst_webrtc_session_description_free (remote);
  g_free (mid);
  gst_object_unref (transceiver);
}

/* Posé sur le thread de fermeture, pour laisser passer sa propre émission. */
static GPrivate in_closer;

typedef struct { GstElement *webrtcbin; GstPromise *promise; } CloseJob;

static gpointer
close_in_thread (gpointer data)
{
  CloseJob *job = data;

  g_private_set (&in_closer, job);
  g_signal_emit_by_name (job->webrtcbin, "close", job->promise);
  g_private_set (&in_closer, NULL);

  if (job->promise)
    gst_promise_unref (job->promise);
  gst_object_unref (job->webrtcbin);
  g_free (job);
  return NULL;
}

/* « close » est RUN_LAST : ce gestionnaire passe avant celui de webrtcbin. */
static void
on_close (GstElement * webrtcbin, GstPromise * promise, gpointer unused)
{
  if (g_private_get (&in_closer))
    return;

  CloseJob *job = g_new0 (CloseJob, 1);
  job->webrtcbin = gst_object_ref (webrtcbin);
  job->promise = promise ? gst_promise_ref (promise) : NULL;

  g_signal_stop_emission_by_name (webrtcbin, "close");
  trace ("fermeture différée");
  g_thread_unref (g_thread_new ("bs-webrtc-close", close_in_thread, job));
}

/* Branché à la création de webrtcbin, donc avant le gestionnaire de WebKit. */
static void
on_element_new (GObject * tracer, GstClockTime ts, GstElement * element)
{
  if (g_str_equal (G_OBJECT_TYPE_NAME (element), "GstWebRTCBin")) {
    trace ("webrtcbin surveillé");
    g_signal_connect (element, "pad-added", G_CALLBACK (on_pad_added), NULL);
    if (g_signal_lookup ("close", G_OBJECT_TYPE (element)))
      g_signal_connect (element, "close", G_CALLBACK (on_close), NULL);
  }
}

static void
bs_mid_fix_init (BsMidFix * self)
{
  gst_tracing_register_hook (GST_TRACER (self), "element-new",
      G_CALLBACK (on_element_new));
}

static void
bs_mid_fix_class_init (BsMidFixClass * klass)
{
}

static gboolean
plugin_init (GstPlugin * plugin)
{
  return gst_tracer_register (plugin, "bsmidfix", bs_mid_fix_get_type ());
}

#define PACKAGE "backspace"
GST_PLUGIN_DEFINE (GST_VERSION_MAJOR, GST_VERSION_MINOR, bsmidfix,
    "WebKitGTK bundled track labelling fix", plugin_init, "1.0", "LGPL",
    "backspace", "https://git.thelasky.fr/thelasky/backspace-clientrs")
