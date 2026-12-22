U=$(id -u alex); runuser -u alex -- env DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$U/bus XDG_RUNTIME_DIR=/run/user/$U gsettings get com.man.desktop.widgets layout
