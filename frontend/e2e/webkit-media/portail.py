#!/usr/bin/env python3
"""Faux portail d'écran (org.freedesktop.portal.ScreenCast) : getDisplayMedia obtient sans
dialogue une image générée, au format de KWin (voir ecran.c).

Usage, sur un bus privé (ecran-virtuel.sh) : portail.py IMAGES_PAR_S [dma|shm]
0 = écran immobile, une seule image. À lancer avant run.py, avec call.html?ecran=portail.
"""
import os
import signal
import socket
import subprocess
import sys
import tempfile
import threading

from gi.repository import Gio, GLib

W, H = 2560, 1440
here = os.path.dirname(os.path.abspath(__file__))
work = tempfile.TemporaryDirectory(prefix="bs-portail.")
flags = subprocess.check_output(["pkg-config", "--cflags", "--libs", "libpipewire-0.3"], text=True).split()
subprocess.check_call(["gcc", "-O2", "-w", f"{here}/ecran.c", "-o", f"{work.name}/ecran", *flags])
NODE = subprocess.Popen([f"{work.name}/ecran", *sys.argv[1:3]], stdout=subprocess.PIPE, text=True)


def stop(*_):
    NODE.kill()
    work.cleanup()
    os._exit(0)


signal.signal(signal.SIGTERM, stop)
NID = next(int(line.split()[-1]) for line in NODE.stdout if "paused" in line)
print("noeud", NID, flush=True)
threading.Thread(target=lambda: [print("ecran:", line.strip(), flush=True) for line in NODE.stdout], daemon=True).start()

XML='''<node><interface name="org.freedesktop.portal.ScreenCast">
<method name="CreateSession"><arg type="a{sv}" direction="in"/><arg type="o" direction="out"/></method>
<method name="SelectSources"><arg type="o" direction="in"/><arg type="a{sv}" direction="in"/><arg type="o" direction="out"/></method>
<method name="Start"><arg type="o" direction="in"/><arg type="s" direction="in"/><arg type="a{sv}" direction="in"/><arg type="o" direction="out"/></method>
<method name="OpenPipeWireRemote"><arg type="o" direction="in"/><arg type="a{sv}" direction="in"/><arg type="h" direction="out"/></method>
<property name="version" type="u" access="read"/><property name="AvailableSourceTypes" type="u" access="read"/><property name="AvailableCursorModes" type="u" access="read"/>
</interface></node>'''

def respond(c,sender,opts,res):
    tok=opts.get('handle_token','t'); path='/org/freedesktop/portal/desktop/request/%s/%s'%(sender[1:].replace('.','_'),tok)
    def go():
        c.emit_signal(sender,path,'org.freedesktop.portal.Request','Response',GLib.Variant('(ua{sv})',(0,res))); return False
    # WebKit n'attend pas les deux premières réponses : elles doivent précéder celle de Start.
    GLib.timeout_add(200 if 'streams' in res else 1,go); return path
def call(c,sender,path,iface,m,params,inv):
    a=params.unpack(); print('appel',m,flush=True)
    if m=='CreateSession':
        s='/org/freedesktop/portal/desktop/session/%s/%s'%(sender[1:].replace('.','_'),a[0].get('session_handle_token','s'))
        inv.return_value(GLib.Variant('(o)',(respond(c,sender,a[0],{'session_handle':GLib.Variant('s',s)}),)))
    elif m=='SelectSources': inv.return_value(GLib.Variant('(o)',(respond(c,sender,a[1],{}),)))
    elif m=='Start':
        inv.return_value(GLib.Variant('(o)',(respond(c,sender,a[2],{'streams':GLib.Variant('a(ua{sv})',[(NID,{'size':GLib.Variant('(ii)',(W,H)),'source_type':GLib.Variant('u',1)})])}),)))
    elif m=='OpenPipeWireRemote':
        s=socket.socket(socket.AF_UNIX); s.connect(os.environ['XDG_RUNTIME_DIR']+'/pipewire-0')
        l=Gio.UnixFDList.new(); l.append(s.fileno()); inv.return_value_with_unix_fd_list(GLib.Variant('(h)',(0,)),l)
def prop(c,s,p,i,n): return GLib.Variant('u',{'version':4,'AvailableSourceTypes':7,'AvailableCursorModes':7}[n])
def bus(c,_n):
    c.register_object('/org/freedesktop/portal/desktop',Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0],call,prop,None)
Gio.bus_own_name(Gio.BusType.SESSION,'org.freedesktop.portal.Desktop',0,bus,lambda *_:print('prêt',flush=True),lambda *_:print('nom perdu',flush=True))
GLib.timeout_add_seconds(90, stop)  # ne survit pas à un essai interrompu
GLib.MainLoop().run()
