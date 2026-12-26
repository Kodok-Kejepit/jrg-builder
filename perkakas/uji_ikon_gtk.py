#!/usr/bin/env python3
"""Berkas gambar yang dipilih GTK untuk tiap berkas: `python3 uji_ikon_gtk.py berkas...` (butuh python3-gi dan layar)."""
import sys

import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gio, Gtk  # noqa: E402

tema = Gtk.IconTheme.get_default() or Gtk.IconTheme.new()
for p in sys.argv[1:]:
    ikon = Gio.File.new_for_path(p).query_info("standard::icon", 0, None).get_icon()
    ada = tema.lookup_by_gicon(ikon, 48, 0)
    print(p.rsplit("/", 1)[-1], ada.get_filename() if ada else "TIDAK ADA")
