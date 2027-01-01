# A StatusNotifierWatcher and a notification server that only write down what
# they are told.
import dbus, dbus.service, dbus.mainloop.glib
from gi.repository import GLib
dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
W = "org.kde.StatusNotifierWatcher"
class Watcher(dbus.service.Object):
    items = []
    @dbus.service.method(W, in_signature="s", sender_keyword="sender")
    def RegisterStatusNotifierItem(self, service, sender=None):
        print("tray-item", sender if service.startswith("/") else service, flush=True)
        self.items.append(str(service)); self.StatusNotifierItemRegistered(service)
    @dbus.service.method(W, in_signature="s")
    def RegisterStatusNotifierHost(self, service): pass
    @dbus.service.signal(W, signature="s")
    def StatusNotifierItemRegistered(self, service): pass
    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="ss", out_signature="v")
    def Get(self, i, p): return self.GetAll(i)[p]
    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="s", out_signature="a{sv}")
    def GetAll(self, i):
        return {"IsStatusNotifierHostRegistered": True, "ProtocolVersion": dbus.Int32(0),
                "RegisteredStatusNotifierItems": dbus.Array(self.items, signature="s")}
N = "org.freedesktop.Notifications"
class Notes(dbus.service.Object):
    n = 0
    @dbus.service.method(N, in_signature="susssasa{sv}i", out_signature="u")
    def Notify(self, app, rid, icon, title, body, actions, hints, timeout):
        self.n += 1; print("notify", repr(str(title)), repr(str(body)), flush=True); return dbus.UInt32(self.n)
    @dbus.service.method(N, out_signature="as")
    def GetCapabilities(self): return ["body"]
    @dbus.service.method(N, out_signature="ssss")
    def GetServerInformation(self): return ("log", "log", "1", "1.2")
    @dbus.service.method(N, in_signature="u")
    def CloseNotification(self, i): pass
a = dbus.service.BusName(W, bus); b = dbus.service.BusName(N, bus)
w = Watcher(bus, "/StatusNotifierWatcher"); n = Notes(bus, "/org/freedesktop/Notifications")
GLib.MainLoop().run()
