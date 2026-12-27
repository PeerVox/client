// Écran fictif : nœud PipeWire BGRA en DMABuf linéaire, daté, comme KWin.
// Usage : ecran IMAGES_PAR_S [dma|gbm|shm] : tampon udmabuf, alloué par la carte graphique, ou mémoire ; 0 = une seule image. Compilé par portail.py.
#define _GNU_SOURCE
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <unistd.h>
#include <linux/udmabuf.h>
#include <gbm.h>
#include <pipewire/pipewire.h>
#include <spa/param/video/format-utils.h>
#include <spa/param/buffers.h>
#include <spa/buffer/meta.h>
#include <time.h>
#ifndef W // choisi par portail.py (TAILLE)
#define W 2560
#define H 1440
#endif
#define SZ (W*H*4)
static struct pw_main_loop *loop; static struct pw_stream *st; static struct spa_source *timer; static int fps, n, shm; static struct gbm_device *gbm;
struct ub { void *map; struct gbm_bo *bo; };
static void add_buffer(void *d, struct pw_buffer *b) {
  struct spa_data *p = b->buffer->datas; struct ub *u = calloc(1, sizeof *u);
  if (gbm) {
    u->bo = gbm_bo_create(gbm, W, H, GBM_FORMAT_ARGB8888, GBM_BO_USE_LINEAR | GBM_BO_USE_RENDERING);
    p->fd = gbm_bo_get_fd(u->bo); p->type = SPA_DATA_DmaBuf; p->flags = SPA_DATA_FLAG_READWRITE; p->maxsize = 0; p->mapoffset = 0; p->data = NULL;
    p->chunk->size = SZ; p->chunk->stride = gbm_bo_get_stride(u->bo); p->chunk->offset = 0; b->user_data = u; return;
  }
  int m = memfd_create("ecran", MFD_ALLOW_SEALING); ftruncate(m, SZ); fcntl(m, F_ADD_SEALS, F_SEAL_SHRINK);
  u->map = mmap(0, SZ, PROT_READ|PROT_WRITE, MAP_SHARED, m, 0);
  if (!shm) { int g = open("/dev/udmabuf", O_RDWR); struct udmabuf_create c = { m, 0, 0, SZ }; p->fd = ioctl(g, UDMABUF_CREATE, &c); close(g); close(m); p->type = SPA_DATA_DmaBuf; }
  else { p->fd = m; p->type = SPA_DATA_MemFd; }
  p->flags = SPA_DATA_FLAG_READWRITE; p->maxsize = SZ; p->mapoffset = 0; p->data = NULL;
  p->chunk->size = SZ; p->chunk->stride = W*4; p->chunk->offset = 0; b->user_data = u;
}
static void frame(void *d, uint64_t e) {
  struct pw_buffer *b = pw_stream_dequeue_buffer(st); if (!b) return;
  struct ub *u = b->user_data; uint32_t stride = W*4; void *lock = NULL;
  uint32_t *px = u->bo ? gbm_bo_map(u->bo, 0, 0, W, H, GBM_BO_TRANSFER_WRITE, &stride, &lock) : u->map, c = 0xff000000u | ((0x2060a0u + (n%60)*0x020000u) & 0xffffff);
  for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) px[y*(stride/4) + x] = c;
  if (u->bo) gbm_bo_unmap(u->bo, lock);
  struct spa_meta_header *h = spa_buffer_find_meta_data(b->buffer, SPA_META_Header, sizeof *h); struct timespec now; clock_gettime(CLOCK_MONOTONIC, &now);
  if (h && !getenv("SANS_DATE")) { h->pts = SPA_TIMESPEC_TO_NSEC(&now); h->flags = 0; h->seq = n; h->dts_offset = 0; }
  b->buffer->datas[0].chunk->size = SZ; b->buffer->datas[0].chunk->stride = u->bo ? gbm_bo_get_stride(u->bo) : W*4;
  pw_stream_queue_buffer(st, b); if (!n++) { printf("premiere image\n"); fflush(stdout); }
}
static void state(void *d, enum pw_stream_state o, enum pw_stream_state s, const char *err) {
  printf("etat %s %s noeud %u\n", pw_stream_state_as_string(s), err ? err : "", pw_stream_get_node_id(st)); fflush(stdout);
  if (s == PW_STREAM_STATE_STREAMING) { struct timespec a = {0, 1000000}, i = {0, fps ? 1000000000/fps : 0}; pw_loop_update_timer(pw_main_loop_get_loop(loop), timer, &a, &i, false); }
}
static void param(void *d, uint32_t id, const struct spa_pod *f) {
  if (!f || id != SPA_PARAM_Format) return;
  uint8_t buf[1024]; struct spa_pod_builder b = SPA_POD_BUILDER_INIT(buf, sizeof buf); const struct spa_pod *p[2];
  p[1] = spa_pod_builder_add_object(&b, SPA_TYPE_OBJECT_ParamMeta, SPA_PARAM_Meta, SPA_PARAM_META_type, SPA_POD_Id(SPA_META_Header), SPA_PARAM_META_size, SPA_POD_Int(sizeof(struct spa_meta_header)));
  p[0] = spa_pod_builder_add_object(&b, SPA_TYPE_OBJECT_ParamBuffers, SPA_PARAM_Buffers,
    SPA_PARAM_BUFFERS_buffers, SPA_POD_CHOICE_RANGE_Int(4, 2, 8), SPA_PARAM_BUFFERS_blocks, SPA_POD_Int(1),
    SPA_PARAM_BUFFERS_size, SPA_POD_Int(SZ), SPA_PARAM_BUFFERS_stride, SPA_POD_Int(W*4),
    SPA_PARAM_BUFFERS_dataType, SPA_POD_CHOICE_FLAGS_Int(1 << (shm ? SPA_DATA_MemFd : SPA_DATA_DmaBuf)));
  pw_stream_update_params(st, p, 2); printf("format ok\n"); fflush(stdout);
}
static const struct pw_stream_events ev = { PW_VERSION_STREAM_EVENTS, .add_buffer = add_buffer, .state_changed = state, .param_changed = param };
int main(int c, char **v) {
  fps = atoi(v[1]); shm = c > 2 && !strcmp(v[2], "shm");
  if (c > 2 && !strcmp(v[2], "gbm") && !(gbm = gbm_create_device(open("/dev/dri/renderD128", O_RDWR)))) return 1;
  pw_init(0, 0); loop = pw_main_loop_new(0);
  timer = pw_loop_add_timer(pw_main_loop_get_loop(loop), frame, 0);
  st = pw_stream_new_simple(pw_main_loop_get_loop(loop), "banc-peervox-ecran", pw_properties_new(PW_KEY_MEDIA_CLASS, "Video/Source", PW_KEY_NODE_NAME, "banc-peervox-ecran", NULL), &ev, 0);
  uint8_t buf[1024]; struct spa_pod_builder b = SPA_POD_BUILDER_INIT(buf, sizeof buf); struct spa_pod_frame f; const struct spa_pod *p[1];
  spa_pod_builder_push_object(&b, &f, SPA_TYPE_OBJECT_Format, SPA_PARAM_EnumFormat);
  spa_pod_builder_add(&b, SPA_FORMAT_mediaType, SPA_POD_Id(SPA_MEDIA_TYPE_video), SPA_FORMAT_mediaSubtype, SPA_POD_Id(SPA_MEDIA_SUBTYPE_raw), SPA_FORMAT_VIDEO_format, SPA_POD_Id(SPA_VIDEO_FORMAT_BGRA), 0);
  if (!shm) { spa_pod_builder_prop(&b, SPA_FORMAT_VIDEO_modifier, SPA_POD_PROP_FLAG_MANDATORY); spa_pod_builder_long(&b, 0); }
  spa_pod_builder_add(&b, SPA_FORMAT_VIDEO_size, SPA_POD_Rectangle(&SPA_RECTANGLE(W, H)), SPA_FORMAT_VIDEO_framerate, SPA_POD_Fraction(&SPA_FRACTION(0, 1)),
    SPA_FORMAT_VIDEO_maxFramerate, SPA_POD_CHOICE_RANGE_Fraction(&SPA_FRACTION(60, 1), &SPA_FRACTION(1, 1), &SPA_FRACTION(60, 1)), 0);
  p[0] = spa_pod_builder_pop(&b, &f);
  pw_stream_connect(st, PW_DIRECTION_OUTPUT, PW_ID_ANY, PW_STREAM_FLAG_DRIVER | PW_STREAM_FLAG_ALLOC_BUFFERS, p, 1);
  pw_main_loop_run(loop); return 0;
}
