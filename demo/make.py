# SPDX-License-Identifier: Apache-2.0
# The demo catalogue: a made-up organisation, Example Instruments. Real part numbers from the public
# facts, with made-up offers, shelf and needs; two made-up parts (maker "Example Semiconductors") show
# what an end-of-life warning looks like. Sellers' codes are made up and carry no links.
#   python3 demo/make.py && SOURCECRAFT_HOME=demo sourcecraft web OUT --org example --facts facts --demo
import json, os, random

random.seed(7)
here = os.path.join(os.path.dirname(os.path.abspath(__file__)), "example")
os.makedirs(os.path.join(here, "parts"), exist_ok=True)
os.makedirs(os.path.join(here, "prices"), exist_ok=True)
SEEN = "2026-12-05T06:00:00Z"

def src(seller, n, price, stock, moq=1, cur="EUR"):
    steps = [1, 10, 100, 1000] if moq == 1 else [moq, moq * 10]
    br = [[q, round(price * f, 5)] for q, f in zip(steps, [1, 0.82, 0.61, 0.48])]
    return {"seller": seller, "code": f"DEMO-{seller[:2].upper()}-{n:04d}", "stock": stock, "moq": moq, "currency": cur if seller != "jlcpcb" else "USD", "breaks": br, "seen": SEEN}

P = [
  # mpn, maker, description, package, lifecycle, sources, preferred, alternates
  ("STM32F072C8T6", "STMicroelectronics", "Microcontroller, Arm Cortex-M0, 64 KB flash, USB, CAN", "LQFP-48", "Active", [("digikey", 3.42, 4120), ("jlcpcb", 2.95, 1800)], True, []),
  ("USBLC6-4SC6", "STMicroelectronics", "ESD protection, 4 lines, low capacitance", "SOT-23-6", "Active", [("digikey", 0.41, 52000), ("jlcpcb", 0.12, 98000)], True, []),
  ("ESDA6V1BC6", "STMicroelectronics", "TVS array, 4 lines, bidirectional", "SOT-23-6", "Active", [("digikey", 0.38, 8800)], True, [("USBLC6-4SC6", "functional")]),
  ("BSS123", "Diodes", "MOSFET, N-channel, 100 V, small signal", "SOT-23", "Active", [("digikey", 0.17, 120000), ("jlcpcb", 0.02, 450000)], True, [("BSS123LT1G", "drop-in")]),
  ("AZ1117CH-3.3TRG1", "Diodes", "LDO regulator, 3.3 V, 1 A", "SOT-223", "Active", [("digikey", 0.36, 31000), ("jlcpcb", 0.09, 76000)], True, []),
  ("FXMA108BQX", "onsemi", "Voltage translator, 8 bits, dual supply", "WQFN-20", "Active", [("digikey", 1.95, 140)], False, []),
  ("TPS63810YFFR", "Texas-Instruments", "Buck-boost converter, 2.5 A, I2C", "DSBGA-15", "Active", [("digikey", 2.61, 6100), ("jlcpcb", 1.88, 420)], False, []),
  ("BZV55B3V6", "Nexperia", "Zener diode, 3.6 V, 2 %", "MiniMELF", "Active", [("digikey", 0.11, 27000)], False, []),
  ("EE2-5NU", "KEMET", "Signal relay, DPDT, 5 V coil", "SMD", "Active", [("digikey", 2.48, 960)], False, []),
  ("PTS647SN50SMTR2LFS", "C-and-K", "Tactile switch, 4.5 × 4.5 mm, SMT", "SMD", "Active", [("digikey", 0.29, 15500), ("jlcpcb", 0.11, 3200)], True, []),
  ("EXS-1024", "Example Semiconductors", "Real-time clock with battery switch-over (made-up part)", "MSOP-8", "Last Time Buy", [("digikey", 1.12, 2300)], False, []),
  ("EXS-7700A", "Example Semiconductors", "Sensor interface, 24-bit (made-up part)", "QFN-24", "Obsolete", [("digikey", 6.80, 35)], False, []),
  ("Generic 10k 1% 0603", "", "Resistor 10 kΩ 1 % 0603, any approved maker", "0603", "", [("jlcpcb", 0.002, 2000000, 100)], True, [("RC0603FR-0710KL", "drop-in"), ("0603WAF1002T5E", "drop-in")]),
  ("Generic 100n X7R 0603", "", "Capacitor 100 nF 50 V X7R 0603, any approved maker", "0603", "", [("jlcpcb", 0.003, 3100000, 100)], True, [("CL10B104KB8NNNC", "drop-in"), ("0603B104K500NT", "drop-in")]),
  ("Generic 4u7 X5R 0603", "", "Capacitor 4.7 µF 10 V X5R 0603, any approved maker", "0603", "", [("jlcpcb", 0.008, 940000, 100)], True, [("CL10A475KP8NNNC", "drop-in")]),
]
for f in os.listdir(os.path.join(here, "parts")):
    os.remove(os.path.join(here, "parts", f))
for i, (mpn, maker, desc, pkg, life, ss, pref, alt) in enumerate(P, 1):
    pid = f"P{i:04d}"
    sources = [src(s[0], i, s[1], s[2], *(s[3:] or [1])) for s in ss]
    j = {"id": pid, "mpn": mpn, "maker": maker, "description": desc, "package": pkg, "category": "", "lifecycle": life,
         "datasheet": "", "preferred": pref, **({"generic": True} if mpn.startswith("Generic") else {}), "alternates": [{"mpn": m, "kind": k} for m, k in alt], "links": [], "sources": sources, "cad": {}, "added": "2026-11-20T10:00:00Z"}
    json.dump(j, open(os.path.join(here, "parts", pid + ".json"), "w"), indent=2, ensure_ascii=False)

places = ["A1-03", "A1-07", "A2-01", "B1-04", "B2-02", "C1-01"]
shelf = {1: 40, 2: 300, 4: 1200, 5: 150, 6: 12, 7: 25, 10: 200, 11: 60, 13: 5000, 14: 8000, 15: 2000}
lots = [{"id": f"L{n:04d}", "part": f"P{p:04d}", "qty": q, "left": q, "place": places[n % len(places)], "seller": "digikey",
         "price": None, "date": "2026-10-%02d" % (1 + n)} for n, (p, q) in enumerate(shelf.items(), 1)]
for l in lots:
    l.pop("price")
json.dump({"lots": lots}, open(os.path.join(here, "stock.json"), "w"), indent=2)

needs = [("sensor-node run 26/1", 1, 100), ("sensor-node run 26/1", 6, 100), ("usb-programmer pilot", 7, 50), ("usb-programmer pilot", 9, 50)]
json.dump({"needs": [{"id": f"N{k:04d}", "project": pr, "part": f"P{p:04d}", "qty": q, "added": "2026-12-01T09:00:00Z"} for k, (pr, p, q) in enumerate(needs, 1)],
           "orders": []}, open(os.path.join(here, "needs.json"), "w"), indent=2)
def bom(*lines):
    return [{"part": f"P{p:04d}", "qty": q, "refs": r, "value": v, "footprint": fp} for p, q, r, v, fp in lines]

products = [
  {"id": "sensor-node", "name": "Sensor node", "state": "prod", "rev": "B", "build": 2000,
   "bom": bom((1, 1, "U1", "STM32F072C8T6", "LQFP-48"), (2, 1, "U4", "USBLC6-4SC6", "SOT-23-6"), (5, 1, "U6", "AZ1117-3.3", "SOT-223"),
              (6, 1, "U2", "FXMA108", "WQFN-20"), (11, 1, "U9", "EXS-1024", "MSOP-8"), (13, 12, "R1-R12", "10k", "R_0603"),
              (14, 18, "C1-C18", "100n", "C_0603"), (15, 4, "C19-C22", "4u7", "C_0603"))
          + [{"part": "", "qty": 1, "refs": "J1", "value": "USB-C receptacle", "footprint": "USB_C_Receptacle"}],
   "states": [{"state": "dev", "at": "2025-03-02T09:00:00Z"}, {"state": "pilot", "at": "2025-09-15T09:00:00Z"}, {"state": "prod", "at": "2026-01-20T09:00:00Z"}]},
  {"id": "usb-programmer", "name": "USB programmer", "state": "pilot", "rev": "A", "build": 300,
   "bom": bom((1, 1, "U1", "STM32F072C8T6", "LQFP-48"), (3, 2, "D1,D2", "ESDA6V1BC6", "SOT-23-6"), (4, 2, "Q1,Q2", "BSS123", "SOT-23"),
              (7, 1, "U3", "TPS63810", "DSBGA-15"), (9, 1, "K1", "EE2-5NU", "Relay"), (10, 1, "SW1", "PTS647", "SW_SMD"),
              (13, 6, "R1-R6", "10k", "R_0603"), (14, 9, "C1-C9", "100n", "C_0603")),
   "states": [{"state": "dev", "at": "2026-05-10T09:00:00Z"}, {"state": "pilot", "at": "2026-11-02T09:00:00Z"}]},
  {"id": "analog-front-end", "name": "Analog front end", "state": "dev", "rev": "", "build": 0,
   "bom": bom((12, 1, "U1", "EXS-7700A", "QFN-24"), (8, 1, "D1", "BZV55B3V6", "MiniMELF"), (14, 6, "C1-C6", "100n", "C_0603")),
   "states": [{"state": "dev", "at": "2026-10-01T09:00:00Z"}]},
  {"id": "relay-board", "name": "Relay board", "state": "obsolete", "rev": "C", "build": 0,
   "bom": bom((9, 4, "K1-K4", "EE2-5NU", "Relay")),
   "states": [{"state": "prod", "at": "2019-04-01T09:00:00Z"}, {"state": "obsolete", "at": "2024-06-30T09:00:00Z"}]},
]
json.dump({"products": products}, open(os.path.join(here, "products.json"), "w"), indent=2, ensure_ascii=False)
json.dump({"name": "Example Instruments (demo)", "currency": "EUR", "rates": {"EUR": 1, "USD": 0.95}}, open(os.path.join(here, "catalogue.json"), "w"), indent=2)
print("demo catalogue in", here)
