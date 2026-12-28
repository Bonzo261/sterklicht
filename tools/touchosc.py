"""Maakt de voorbeeldlayouts voor TouchOSC in site/layouts/, in het Nederlands en Engels.

    pip install tosclib==0.3.5 numpy pyparsing && python3 tools/touchosc.py
"""
import pathlib, uuid, zlib
import xml.etree.ElementTree as ET
from tosclib.tosc import asRoot
from tosclib.controls import *
from tosclib.elements import OSC, Partial, Trigger, Value

GEEL, NAVY, GRIJS, ROOD = (1.0, .93, 0.0, 1.0), (.10, .17, .40, 1.0), (.16, .18, .22, 1.0), (.75, .2, .2, 1.0)
WIT, ZWART, NIETS = (1.0, 1.0, 1.0, 1.0), (0.0, 0.0, 0.0, 1.0), (0.0, 0.0, 0.0, 0.0)
def props(P, **kw):
    p = P()
    for k, v in kw.items():
        assert hasattr(p, k), k
        object.__setattr__(p, k, v)
    return p.build()
def osc(path, arg="x", conv="FLOAT", send="1"):
    return OSC(send=send, triggers=[Trigger(arg)], path=[Partial(value="/sterklicht/" + path)],
               arguments=[Partial(type="VALUE", conversion=conv, value=arg)])
def fader(path, x, y, w, h, color):
    return Fader(properties=props(FaderProperties, name=path, frame=(x, y, w, h), color=color, cornerRadius=4.0),
                 values=[Value("x", default="0"), Value("touch")], messages=[osc(path)])
def label(name, tekst, x, y, w, h, size=16, color=NIETS, tc=WIT, path=None):
    return Label(properties=props(LabelProperties, name=name, frame=(x, y, w, h), color=color, textSize=size, textColor=tc,
                                  interactive=False, background=color != NIETS, outline=False),
                 values=[Value("text", default=tekst), Value("touch")],
                 messages=[osc(path, "text", "STRING", "0")] if path else [])
def button(path, tekst, x, y, w, h, color, tc=WIT, toggle=False, naam=None):
    return [Button(properties=props(ButtonProperties, name=path, frame=(x, y, w, h), color=color, buttonType=2 if toggle else 0, cornerRadius=6.0),
                   values=[Value("x", default="0"), Value("touch")], messages=[osc(path)]),
            label(path + "-naam", tekst, x + 4, y + h // 2 - 16, w - 8, 32, 18, tc=tc, path=naam)]
TEKST = {
    "nl": dict(koppel="Tik op GO om te koppelen", rook="Rook uit", stoot="Rookstoot", tik="Maat tikken"),
    "en": dict(koppel="Tap GO to pair", rook="Smoke off", stoot="Smoke burst", tik="Tap the beat"),
}
def layout(t):
  k = [label("nu", "", 16, 12, 480, 44, 24, GRIJS, GEEL, "tekst/cue"),
       label("straks", "", 512, 12, 320, 44, 18, GRIJS, WIT, "tekst/volgende"),
       label("koppelen", t["koppel"], 848, 12, 160, 44, 12, GRIJS, WIT, "tekst/koppelen")]
  for i in range(8):
      x = 16 + i * 88
      k += [fader(f"sub/{i+1}", x, 72, 76, 400, NAVY), label(f"sub{i+1}", str(i + 1), x, 476, 76, 32, 13, path=f"tekst/sub/{i+1}")]
  k += [fader("grandmaster", 720, 72, 76, 400, GEEL), label("gm", "Grandmaster", 712, 476, 92, 32, 13)]
  k += button("blackout", "Blackout", 816, 72, 192, 88, ROOD, toggle=True)
  k += button("smokestop", t["rook"], 816, 172, 192, 88, ROOD)
  k += button("smokeburst", t["stoot"], 816, 272, 192, 88, GRIJS)
  k += button("beattap", t["tik"], 816, 372, 192, 88, GRIJS)
  for i in range(4):
      k += button(f"macro/{i+1}", f"Macro {i+1}", 16 + i * 130, 524, 120, 100, GRIJS, naam=f"tekst/macro/{i+1}")
      k += button(f"subgo/{i+1}", f"GO fader {i+1}", 16 + i * 130, 640, 120, 100, GRIJS)
  k += button("back", "Back", 540, 524, 120, 216, GRIJS) + button("pause", "Pause", 672, 524, 120, 216, GRIJS)
  k += button("go", "GO", 808, 524, 200, 216, GEEL, tc=ZWART)
  root = Group(properties=props(GroupProperties, name="Sterklicht", frame=(0, 0, 1024, 768), color=ZWART), children=k)
  # Vaste kenmerken, dan verandert het bestand alleen als de layout verandert.
  for n, c in enumerate([root] + k):
    c.id = str(uuid.uuid5(uuid.NAMESPACE_URL, f"sterklicht/{n}"))
  return ET.tostring(asRoot(root), encoding="UTF-8", xml_declaration=True)

UIT = pathlib.Path(__file__).resolve().parent.parent / "site" / "layouts"
for taal, naam in [("nl", "sterklicht-touchosc.tosc"), ("en", "sterklicht-touchosc-en.tosc")]:
  (UIT / naam).write_bytes(zlib.compress(layout(TEKST[taal])))
