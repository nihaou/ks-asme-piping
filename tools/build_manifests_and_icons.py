#!/usr/bin/env python3
"""
Generate 28 SolidCraft-compliant (path-only M/L/C/Z) 64x64 IFX-palette SVG icons
and structured KO/EN manifests (`plugin.json`, `plugin.en.json`) for ks-asme-piping v0.5.3.
"""
import json
import math
import pathlib
import xml.etree.ElementTree as ET

PROJ_DIR = pathlib.Path(__file__).resolve().parent.parent
ORIG_DIR = PROJ_DIR
ICONS_DIR = PROJ_DIR / "icons"
ICONS_DIR.mkdir(parents=True, exist_ok=True)

BLUE = "#236ead"
SKY = "#b9ddf8"
GRAY = "#8e9faf"
LINE = "#34465b"
KAPPA = 0.55228475


def f(v: float) -> str:
    return f"{v:.2f}".rstrip("0").rstrip(".")


def path_el(d: str, fill: str = BLUE, stroke: str = LINE, sw: float = 2.55) -> str:
    return (
        f'  <path d="{d}" fill="{fill}" stroke="{stroke}" '
        f'stroke-width="{sw}" stroke-linejoin="round" stroke-linecap="round"/>'
    )


def poly_d(pts, closed: bool = True) -> str:
    parts = [f"M{f(pts[0][0])} {f(pts[0][1])}"]
    for x, y in pts[1:]:
        parts.append(f"L{f(x)} {f(y)}")
    if closed:
        parts.append("Z")
    return "".join(parts)


def rect_d(x: float, y: float, w: float, h: float) -> str:
    return poly_d([(x, y), (x + w, y), (x + w, y + h), (x, y + h)], True)


def ellipse_d(cx: float, cy: float, rx: float, ry: float) -> str:
    kx, ky = rx * KAPPA, ry * KAPPA
    return (
        f"M{f(cx + rx)} {f(cy)}"
        f"C{f(cx + rx)} {f(cy + ky)} {f(cx + kx)} {f(cy + ry)} {f(cx)} {f(cy + ry)}"
        f"C{f(cx - kx)} {f(cy + ry)} {f(cx - rx)} {f(cy + ky)} {f(cx - rx)} {f(cy)}"
        f"C{f(cx - rx)} {f(cy - ky)} {f(cx - kx)} {f(cy - ry)} {f(cx)} {f(cy - ry)}"
        f"C{f(cx + kx)} {f(cy - ry)} {f(cx + rx)} {f(cy - ky)} {f(cx + rx)} {f(cy)}Z"
    )


def circle_d(cx: float, cy: float, r: float) -> str:
    return ellipse_d(cx, cy, r, r)


def elbow_bend_d(x0: float, y0: float, x1: float, y1: float, r_out: float, r_in: float, thick: float) -> str:
    cx_o, cy_o = x0 + r_out, y1 + r_out
    ko = r_out * KAPPA
    cx_i, cy_i = x0 + thick + r_in, y1 + thick + r_in
    ki = r_in * KAPPA
    return (
        f"M{f(x0)} {f(y0)}"
        f"L{f(x0)} {f(cy_o)}"
        f"C{f(x0)} {f(cy_o - ko)} {f(cx_o - ko)} {f(y1)} {f(cx_o)} {f(y1)}"
        f"L{f(x1)} {f(y1)}"
        f"L{f(x1)} {f(y1 + thick)}"
        f"L{f(cx_i)} {f(y1 + thick)}"
        f"C{f(cx_i - ki)} {f(y1 + thick)} {f(x0 + thick)} {f(cy_i - ki)} {f(x0 + thick)} {f(cy_i)}"
        f"L{f(x0 + thick)} {f(y0)}Z"
    )


def svg_wrap(title: str, elements: list) -> str:
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">\n'
        f"  <title>{title}</title>\n"
        + "\n".join(elements)
        + "\n</svg>\n"
    )


ICONS = {
    # Main / Entry icons
    "piping.svg": svg_wrap(
        "KS-ASME Piping and Steel",
        [
            path_el(elbow_bend_d(9, 48, 38, 9, 15, 3, 12), BLUE),
            path_el(rect_d(6, 45, 18, 7), SKY),
            path_el(rect_d(35, 6, 7, 18), SKY),
            path_el(
                poly_d([
                    (35, 30), (57, 30), (57, 36), (49, 36), (49, 52),
                    (57, 52), (57, 58), (35, 58), (35, 52), (43, 52), (43, 36), (35, 36),
                ]),
                GRAY,
            ),
        ],
    ),
    "route_pipe.svg": svg_wrap(
        "Pipe Routing",
        [
            path_el("M10 50L10 24C10 18.5 14.5 14 20 14L44 14", "none", SKY, 3.0),
            path_el(elbow_bend_d(12, 52, 52, 12, 18, 4, 14), BLUE),
            path_el(rect_d(9, 48, 20, 7), SKY),
            path_el(rect_d(48, 9, 7, 20), SKY),
            path_el(circle_d(19, 52, 3.5), SKY),
            path_el(circle_d(52, 19, 3.5), SKY),
        ],
    ),
    "attach_flange.svg": svg_wrap(
        "Attach Flange on Path",
        [
            path_el(rect_d(8, 23, 24, 18), GRAY),
            path_el(rect_d(32, 10, 12, 44), BLUE),
            path_el(rect_d(44, 18, 8, 28), SKY),
            path_el(poly_d([(48, 32), (58, 32)], False), "none", LINE, 2.8),
            path_el(poly_d([(53, 27), (58, 32), (53, 37)], False), "none", LINE, 2.8),
        ],
    ),
    "insert_valve.svg": svg_wrap(
        "Insert Valve",
        [
            path_el(rect_d(6, 26, 52, 12), GRAY),
            path_el(rect_d(16, 16, 6, 32), SKY),
            path_el(rect_d(42, 16, 6, 32), SKY),
            path_el(poly_d([(22, 22), (42, 42), (42, 22), (22, 42)]), BLUE),
            path_el(poly_d([(32, 32), (32, 12)], False), "none", LINE, 3.0),
            path_el(rect_d(20, 9, 24, 5), SKY),
        ],
    ),
    # Categories
    "pipe.svg": svg_wrap(
        "Pipe",
        [
            path_el("M16 18L49 18C53.2 18 56 24.3 56 32C56 39.7 53.2 46 49 46L16 46Z", BLUE),
            path_el(ellipse_d(16, 32, 7, 14), SKY),
            path_el(ellipse_d(16, 32, 3.4, 7.6), GRAY),
            path_el(poly_d([(26, 24), (48, 24)], False), "none", SKY, 2.2),
        ],
    ),
    "fitting.svg": svg_wrap(
        "Pipe Fitting",
        [
            path_el(elbow_bend_d(12, 52, 52, 12, 20, 4, 16), BLUE),
            path_el(rect_d(8, 48, 24, 7), SKY),
            path_el(rect_d(48, 8, 7, 24), SKY),
        ],
    ),
    "flange.svg": svg_wrap(
        "Pipe Flange",
        [
            path_el(circle_d(32, 32, 24), BLUE),
            path_el(circle_d(32, 32, 14.5), SKY),
            path_el(circle_d(32, 32, 8.8), GRAY),
        ]
        + [
            path_el(
                circle_d(
                    32 + 19.2 * math.cos(math.radians(a)),
                    32 + 19.2 * math.sin(math.radians(a)),
                    2.5,
                ),
                SKY,
                LINE,
                2.0,
            )
            for a in range(0, 360, 45)
        ],
    ),
    "steel.svg": svg_wrap(
        "Structural Steel",
        [
            path_el(
                poly_d([
                    (12, 10), (52, 10), (52, 20), (38, 20), (38, 44),
                    (52, 44), (52, 54), (12, 54), (12, 44), (26, 44), (26, 20), (12, 20),
                ]),
                BLUE,
            ),
            path_el(rect_d(16, 13, 32, 4), SKY, SKY, 0.5),
        ],
    ),
    # Fittings
    "elbow90.svg": svg_wrap(
        "90-deg Elbow",
        [
            path_el(elbow_bend_d(12, 52, 52, 12, 20, 4, 16), BLUE),
            path_el(rect_d(9, 48, 22, 6), SKY),
            path_el(rect_d(48, 9, 6, 22), SKY),
        ],
    ),
    "elbow45.svg": svg_wrap(
        "45-deg Elbow",
        [
            path_el("M12 50L12 34C12 29 14 25 18 21L34 8L46 20L30 35L30 50Z", BLUE),
            path_el(rect_d(9, 47, 24, 6), SKY),
            path_el(poly_d([(32, 6), (48, 22), (44, 26), (28, 10)]), SKY),
        ],
    ),
    "tee.svg": svg_wrap(
        "Equal Tee",
        [
            path_el(
                poly_d([
                    (8, 22), (56, 22), (56, 40), (41, 40), (41, 55),
                    (23, 55), (23, 40), (8, 40),
                ]),
                BLUE,
            ),
            path_el(rect_d(6, 19, 6, 24), SKY),
            path_el(rect_d(52, 19, 6, 24), SKY),
            path_el(rect_d(20, 51, 24, 6), SKY),
        ],
    ),
    "reducer.svg": svg_wrap(
        "Concentric Reducer",
        [
            path_el(
                poly_d([
                    (10, 14), (22, 14), (42, 24), (54, 24),
                    (54, 40), (42, 40), (22, 50), (10, 50),
                ]),
                BLUE,
            ),
            path_el(rect_d(7, 12, 6, 40), SKY),
            path_el(rect_d(51, 22, 6, 20), SKY),
        ],
    ),
    "elbow_lr.svg": svg_wrap(
        "Long Radius 1.5D",
        [
            path_el(elbow_bend_d(10, 54, 54, 10, 26, 12, 14), BLUE),
            path_el("M30 50C30 39 39 30 50 30", "none", SKY, 2.5),
        ],
    ),
    "elbow_sr.svg": svg_wrap(
        "Short Radius 1.0D",
        [
            path_el(elbow_bend_d(14, 54, 50, 14, 14, 2, 16), GRAY),
            path_el(rect_d(11, 48, 22, 6), SKY),
            path_el(rect_d(46, 11, 6, 22), SKY),
        ],
    ),
    # Flanges & Facings
    "flange_wn.svg": svg_wrap(
        "Weld Neck Flange",
        [
            path_el(rect_d(10, 8, 10, 48), BLUE),
            path_el(poly_d([(20, 18), (44, 24), (54, 24), (54, 40), (44, 40), (20, 46)]), GRAY),
            path_el(rect_d(10, 24, 44, 16), SKY),
        ],
    ),
    "flange_so.svg": svg_wrap(
        "Slip-On Flange",
        [
            path_el(rect_d(14, 8, 12, 48), BLUE),
            path_el(rect_d(26, 18, 14, 28), GRAY),
            path_el(rect_d(14, 24, 26, 16), SKY),
        ],
    ),
    "flange_bl.svg": svg_wrap(
        "Blind Flange",
        [
            path_el(rect_d(20, 8, 18, 48), BLUE),
            path_el(rect_d(38, 16, 6, 32), SKY),
            path_el(poly_d([(20, 16), (38, 16)], False), "none", SKY, 2.4),
            path_el(poly_d([(20, 48), (38, 48)], False), "none", SKY, 2.4),
        ],
    ),
    "facing_rf.svg": svg_wrap(
        "Raised Face RF",
        [
            path_el(rect_d(16, 8, 16, 48), GRAY),
            path_el(rect_d(32, 17, 8, 30), BLUE),
            path_el(rect_d(16, 24, 24, 16), SKY),
        ],
    ),
    "facing_ff.svg": svg_wrap(
        "Flat Face FF",
        [
            path_el(rect_d(20, 8, 18, 48), BLUE),
            path_el(rect_d(20, 24, 18, 16), SKY),
            path_el(poly_d([(38, 8), (38, 56)], False), "none", SKY, 3.0),
        ],
    ),
    # Valve types (5 types)
    "valve_gate.svg": svg_wrap(
        "Gate Valve",
        [
            path_el(rect_d(10, 16, 7, 32), SKY),
            path_el(rect_d(47, 16, 7, 32), SKY),
            path_el(rect_d(17, 25, 30, 14), BLUE),
            path_el(rect_d(26, 18, 12, 24), GRAY),
            path_el(poly_d([(32, 18), (32, 10)], False), "none", LINE, 2.8),
            path_el(rect_d(20, 7, 24, 5), SKY),
        ],
    ),
    "valve_ball.svg": svg_wrap(
        "Ball Valve",
        [
            path_el(rect_d(10, 16, 7, 32), SKY),
            path_el(rect_d(47, 16, 7, 32), SKY),
            path_el(rect_d(17, 26, 30, 12), GRAY),
            path_el(circle_d(32, 32, 12), BLUE),
            path_el(poly_d([(32, 20), (32, 11), (50, 11)], False), "none", LINE, 3.2),
            path_el(rect_d(34, 8, 16, 6), SKY),
        ],
    ),
    "valve_globe.svg": svg_wrap(
        "Globe Valve",
        [
            path_el(rect_d(10, 16, 7, 32), SKY),
            path_el(rect_d(47, 16, 7, 32), SKY),
            path_el(ellipse_d(32, 34, 15, 13), BLUE),
            path_el(rect_d(27, 18, 10, 8), GRAY),
            path_el(poly_d([(32, 18), (32, 10)], False), "none", LINE, 2.8),
            path_el(rect_d(21, 7, 22, 5), SKY),
        ],
    ),
    "valve_check.svg": svg_wrap(
        "Check Valve",
        [
            path_el(rect_d(10, 16, 7, 32), SKY),
            path_el(rect_d(47, 16, 7, 32), SKY),
            path_el(rect_d(17, 22, 30, 20), BLUE),
            path_el(poly_d([(24, 24), (40, 32), (24, 40)]), SKY),
            path_el(rect_d(38, 23, 4, 18), SKY),
        ],
    ),
    "valve_butterfly.svg": svg_wrap(
        "Butterfly Valve",
        [
            path_el(circle_d(32, 36, 17), BLUE),
            path_el(circle_d(32, 36, 10), SKY),
            path_el(poly_d([(25, 43), (39, 29)], False), "none", LINE, 3.2),
            path_el(poly_d([(32, 19), (32, 10), (48, 10)], False), "none", LINE, 3.0),
            path_el(rect_d(33, 7, 16, 5), SKY),
        ],
    ),
    # Structural steel cross-sections (5 types)
    "hbeam.svg": svg_wrap(
        "H-Beam",
        [
            path_el(
                poly_d([
                    (10, 10), (54, 10), (54, 20), (37, 20), (37, 44),
                    (54, 44), (54, 54), (10, 54), (10, 44), (27, 44), (27, 20), (10, 20),
                ]),
                BLUE,
            ),
        ],
    ),
    "channel.svg": svg_wrap(
        "Channel",
        [
            path_el(
                poly_d([
                    (14, 10), (50, 10), (50, 20), (26, 20), (26, 44),
                    (50, 44), (50, 54), (14, 54),
                ]),
                BLUE,
            ),
        ],
    ),
    "angle.svg": svg_wrap(
        "Equal Angle",
        [
            path_el(
                poly_d([
                    (14, 10), (26, 10), (26, 42), (50, 42), (50, 54), (14, 54),
                ]),
                BLUE,
            ),
        ],
    ),
    "ipe.svg": svg_wrap(
        "I-Beam IPE",
        [
            path_el(
                poly_d([
                    (16, 8), (48, 8), (48, 17), (36, 17), (36, 47),
                    (48, 47), (48, 56), (16, 56), (16, 47), (28, 47), (28, 17), (16, 17),
                ]),
                GRAY,
            ),
            path_el(rect_d(28, 17, 8, 30), BLUE),
        ],
    ),
    "shs.svg": svg_wrap(
        "Square Tube SHS",
        [
            path_el(rect_d(10, 10, 44, 44), BLUE),
            path_el(rect_d(20, 20, 24, 24), SKY),
        ],
    ),
}


def attach_icons_to_oneof(prop: dict, icon_map: dict):
    if "oneOf" in prop:
        for opt in prop["oneOf"]:
            c = opt.get("const")
            if c in icon_map:
                opt["x-solidcraft-icon"] = icon_map[c]


def build_manifest(orig_pj: dict, lang: str) -> dict:
    is_en = (lang == "en")
    orig_entries = {e["name"]: e for e in orig_pj["runtime"]["entries"]}

    # Shared $defs extracted from repeated enums across entries
    dn_oneof = orig_entries["make"]["input_schema"]["properties"]["dn"]["oneOf"]
    branch_dn_oneof = orig_entries["route-pipe"]["input_schema"]["properties"]["branch_dn"]["oneOf"]
    sch_ks_oneof = orig_entries["make"]["input_schema"]["properties"]["schedule_ks"]["oneOf"]
    sch_asme_oneof = orig_entries["make"]["input_schema"]["properties"]["schedule_asme"]["oneOf"]
    rat_ks_oneof = orig_entries["make"]["input_schema"]["properties"]["rating_ks"]["oneOf"]
    rat_asme_oneof = orig_entries["make"]["input_schema"]["properties"]["rating_asme"]["oneOf"]

    def clone(x):
        return json.loads(json.dumps(x))

    fl_ks_oneof = clone(orig_entries["attach-flange"]["input_schema"]["properties"]["flange_type_ks"]["oneOf"])
    fl_asme_oneof = clone(orig_entries["attach-flange"]["input_schema"]["properties"]["flange_type_asme"]["oneOf"])
    facing_oneof = clone(orig_entries["attach-flange"]["input_schema"]["properties"]["facing"]["oneOf"])
    corner_oneof = clone(orig_entries["route-pipe"]["input_schema"]["properties"]["corner_1_elbow"]["oneOf"])

    for opt in fl_ks_oneof:
        opt["x-solidcraft-icon"] = f"icons/flange_{opt['const']}.svg"
    for opt in fl_asme_oneof:
        opt["x-solidcraft-icon"] = f"icons/flange_{opt['const']}.svg"
    for opt in facing_oneof:
        opt["x-solidcraft-icon"] = f"icons/facing_{opt['const']}.svg"
    for opt in corner_oneof:
        if opt["const"] in ("lr", "sr"):
            opt["x-solidcraft-icon"] = f"icons/elbow_{opt['const']}.svg"

    defs = {
        "pick_path": {
            "type": "array",
            "x-solidcraft-selection": {"version": 1, "accept": ["sketch_curve", "edge"]},
        },
        "std_opt": {
            "type": "string",
            "oneOf": clone(orig_entries["route-pipe"]["input_schema"]["properties"]["standard"]["oneOf"]),
            "default": "ks",
        },
        "dn_opt": {
            "type": "string",
            "oneOf": clone(dn_oneof),
            "default": "50",
        },
        "schedule_ks_opt": {
            "type": "string",
            "oneOf": clone(sch_ks_oneof),
            "default": "SPP",
        },
        "schedule_asme_opt": {
            "type": "string",
            "oneOf": clone(sch_asme_oneof),
            "default": "40",
        },
        "rating_ks_opt": {
            "type": "string",
            "oneOf": clone(rat_ks_oneof),
            "default": "10K",
        },
        "rating_asme_opt": {
            "type": "string",
            "oneOf": clone(rat_asme_oneof),
            "default": "CL150",
        },
        "flange_ks_opt": {
            "type": "string",
            "oneOf": fl_ks_oneof,
            "default": "so",
        },
        "flange_asme_opt": {
            "type": "string",
            "oneOf": fl_asme_oneof,
            "default": "so",
        },
        "facing_opt": {
            "type": "string",
            "oneOf": facing_oneof,
            "default": "rf",
        },
        "corner_elbow_opt": {
            "type": "string",
            "oneOf": corner_oneof,
            "default": "lr",
        },
        "corner_radius_opt": {
            "type": "number",
            "minimum": 1,
            "maximum": 5000,
            "default": 100,
        },
        "part_source_opt": {
            "type": "string",
            "oneOf": [
                {
                    "const": "library_first",
                    "title": (
                        "Family Library First (.sc + Piping_Library)"
                        if is_en
                        else "라이브러리 우선 (.sc 패밀리 + Piping_Library)"
                    ),
                },
                {
                    "const": "parametric",
                    "title": (
                        "Parametric Direct (Piping_Library + Hide History)"
                        if is_en
                        else "파라메트릭 직접 생성 (서브어셈블리 + 히스토리 숨김)"
                    ),
                },
            ],
            "default": "library_first",
        },
    }

    def ref_prop(def_name: str, orig_p: dict, extra: dict = None) -> dict:
        out = {"$ref": f"#/$defs/{def_name}"}
        for k in ("title", "description", "default", "x-solidcraft-visible-when", "x-solidcraft-section"):
            if k in orig_p:
                out[k] = orig_p[k]
        if extra:
            out.update(extra)
        return out

    # 1) route-pipe
    rp_orig = clone(orig_entries["route-pipe"]["input_schema"]["properties"])
    rp_props = {}
    rp_sec1 = "1. Path & Pipe Size" if is_en else "1. 경로 및 관경 규격"
    rp_sec2 = "2. Corner Elbows (R)" if is_en else "2. 코너 엘보우 (R)"
    rp_sec3 = "3. Branch (Tee) & Reducer" if is_en else "3. T 분기 · 이경(레듀샤) 연결"
    rp_sec4 = "4. End Flanges & Gasket" if is_en else "4. 끝단 플랜지 · 가스켓"

    for k, v in rp_orig.items():
        if k == "path_selection":
            rp_props[k] = ref_prop("pick_path", v, {"x-solidcraft-section": rp_sec1})
        elif k in ("branch_selection", "reducer_selection"):
            rp_props[k] = ref_prop("pick_path", v)
        elif k == "standard":
            rp_props[k] = ref_prop("std_opt", v)
        elif k == "dn":
            rp_props[k] = ref_prop("dn_opt", v)
        elif k == "schedule_ks":
            rp_props[k] = ref_prop("schedule_ks_opt", v)
        elif k == "schedule_asme":
            rp_props[k] = ref_prop("schedule_asme_opt", v)
        elif k == "auto_elbow":
            v["x-solidcraft-section"] = rp_sec2
            rp_props[k] = v
        elif k == "pipe_elbow_radius":
            attach_icons_to_oneof(v, {"lr": "icons/elbow_lr.svg", "sr": "icons/elbow_sr.svg"})
            rp_props[k] = v
        elif k.startswith("corner_") and k.endswith("_elbow"):
            rp_props[k] = ref_prop("corner_elbow_opt", v)
        elif k.startswith("corner_") and k.endswith("_radius"):
            rp_props[k] = ref_prop("corner_radius_opt", v)
        elif k == "add_branch_tee":
            v["x-solidcraft-section"] = rp_sec3
            rp_props[k] = v
        elif k == "reducer_dn":
            rp_props[k] = ref_prop("dn_opt", v, {"default": "40"})
        elif k == "add_end_flange":
            v["x-solidcraft-section"] = rp_sec4
            rp_props[k] = v
        elif k == "rating_ks":
            rp_props[k] = ref_prop("rating_ks_opt", v)
        elif k == "rating_asme":
            rp_props[k] = ref_prop("rating_asme_opt", v)
        elif k in ("start_flange_type_ks", "end_flange_type_ks"):
            rp_props[k] = ref_prop("flange_ks_opt", v)
        elif k in ("start_flange_type_asme", "end_flange_type_asme"):
            rp_props[k] = ref_prop("flange_asme_opt", v)
        elif k in ("start_flange_facing", "end_flange_facing"):
            rp_props[k] = ref_prop("facing_opt", v)
        else:
            rp_props[k] = v

    # 2) attach-flange
    af_orig = clone(orig_entries["attach-flange"]["input_schema"]["properties"])
    af_props = {}
    af_sec1 = "1. Path & Attachment Position" if is_en else "1. 부착 경로 및 위치"
    af_sec2 = "2. Flange Spec & Type" if is_en else "2. 플랜지 규격 및 형식"
    for k, v in af_orig.items():
        if k == "path_selection":
            af_props[k] = ref_prop("pick_path", v, {"x-solidcraft-section": af_sec1})
        elif k == "standard":
            af_props[k] = ref_prop("std_opt", v, {"x-solidcraft-section": af_sec2})
        elif k == "dn":
            af_props[k] = ref_prop("dn_opt", v)
        elif k == "rating_ks":
            af_props[k] = ref_prop("rating_ks_opt", v)
        elif k == "rating_asme":
            af_props[k] = ref_prop("rating_asme_opt", v)
        elif k == "flange_type_ks":
            af_props[k] = ref_prop("flange_ks_opt", v)
        elif k == "flange_type_asme":
            af_props[k] = ref_prop("flange_asme_opt", v, {"default": "wn"})
        elif k == "facing":
            af_props[k] = ref_prop("facing_opt", v)
        else:
            af_props[k] = v

    # 3) insert-valve
    iv_orig = clone(orig_entries["insert-valve"]["input_schema"]["properties"])
    iv_props = {}
    iv_sec1 = "1. Valve Type & Position" if is_en else "1. 밸브 종류 및 삽입 위치"
    iv_sec2 = "2. Standard & Mating Flanges" if is_en else "2. 규격 및 상대 플랜지"
    for k, v in iv_orig.items():
        if k == "path_selection":
            iv_props[k] = ref_prop("pick_path", v, {"x-solidcraft-section": iv_sec1})
        elif k == "valve_type":
            attach_icons_to_oneof(v, {
                "gate": "icons/valve_gate.svg",
                "ball": "icons/valve_ball.svg",
                "globe": "icons/valve_globe.svg",
                "check": "icons/valve_check.svg",
                "butterfly": "icons/valve_butterfly.svg",
            })
            iv_props[k] = v
        elif k == "standard":
            iv_props[k] = ref_prop("std_opt", v, {"x-solidcraft-section": iv_sec2})
        elif k == "dn":
            iv_props[k] = ref_prop("dn_opt", v)
        elif k == "rating_ks":
            iv_props[k] = ref_prop("rating_ks_opt", v)
        elif k == "rating_asme":
            iv_props[k] = ref_prop("rating_asme_opt", v)
        else:
            iv_props[k] = v

    # 4) make
    mk_orig = clone(orig_entries["make"]["input_schema"]["properties"])
    mk_props = {}
    mk_sec1 = "1. Component Category" if is_en else "1. 부품 대분류"
    mk_sec2 = "2. Standard & Pipe Size" if is_en else "2. 규격 및 치수"
    mk_sec3 = "3. End Flanges (Pipe)" if is_en else "3. 양단 플랜지 옵션"
    mk_sec4 = "4. Fitting Options" if is_en else "4. 피팅 상세 옵션"
    mk_sec5 = "5. Flange Options" if is_en else "5. 플랜지 상세 옵션"
    mk_sec6 = "6. Structural Steel Options" if is_en else "6. 형강 상세 옵션"
    for k, v in mk_orig.items():
        if k == "category":
            v["x-solidcraft-section"] = mk_sec1
            attach_icons_to_oneof(v, {
                "pipe": "icons/pipe.svg",
                "fitting": "icons/fitting.svg",
                "flange": "icons/flange.svg",
                "steel": "icons/steel.svg",
            })
            mk_props[k] = v
        elif k == "standard":
            mk_props[k] = ref_prop("std_opt", v, {"x-solidcraft-section": mk_sec2})
        elif k == "dn":
            mk_props[k] = ref_prop("dn_opt", v)
        elif k == "schedule_ks":
            mk_props[k] = ref_prop("schedule_ks_opt", v)
        elif k == "schedule_asme":
            mk_props[k] = ref_prop("schedule_asme_opt", v)
        elif k == "add_end_flange":
            v["x-solidcraft-section"] = mk_sec3
            mk_props[k] = v
        elif k in ("start_flange_type_ks", "end_flange_type_ks"):
            mk_props[k] = ref_prop("flange_ks_opt", v)
        elif k in ("start_flange_type_asme", "end_flange_type_asme"):
            mk_props[k] = ref_prop("flange_asme_opt", v)
        elif k in ("start_flange_facing", "end_flange_facing"):
            mk_props[k] = ref_prop("facing_opt", v)
        elif k == "fitting_type":
            v["x-solidcraft-section"] = mk_sec4
            attach_icons_to_oneof(v, {
                "elbow90": "icons/elbow90.svg",
                "elbow45": "icons/elbow45.svg",
                "tee": "icons/tee.svg",
                "reducer_con": "icons/reducer.svg",
            })
            mk_props[k] = v
        elif k == "elbow_radius":
            attach_icons_to_oneof(v, {"lr": "icons/elbow_lr.svg", "sr": "icons/elbow_sr.svg"})
            mk_props[k] = v
        elif k == "rating_ks":
            mk_props[k] = ref_prop("rating_ks_opt", v, {"x-solidcraft-section": mk_sec5})
        elif k == "rating_asme":
            mk_props[k] = ref_prop("rating_asme_opt", v, {"x-solidcraft-section": mk_sec5})
        elif k == "flange_type_ks":
            mk_props[k] = ref_prop("flange_ks_opt", v)
        elif k == "flange_type_asme":
            mk_props[k] = ref_prop("flange_asme_opt", v, {"default": "wn"})
        elif k == "facing":
            mk_props[k] = ref_prop("facing_opt", v)
        elif k == "steel_type":
            v["x-solidcraft-section"] = mk_sec6
            attach_icons_to_oneof(v, {
                "hbeam": "icons/hbeam.svg",
                "channel": "icons/channel.svg",
                "angle": "icons/angle.svg",
                "ipe": "icons/ipe.svg",
                "shs": "icons/shs.svg",
            })
            mk_props[k] = v
        else:
            mk_props[k] = v

    slot_titles = {
        "route-pipe": ("KS/ASME Pipe Routing" if is_en else "KS·ASME 배관 라우팅"),
        "attach-flange": ("KS/ASME Attach Flange" if is_en else "KS·ASME 플랜지 부착"),
        "insert-valve": ("KS/ASME Insert Valve" if is_en else "KS·ASME 밸브 삽입"),
        "make": ("KS/ASME Pipes, Fittings & Steel" if is_en else "KS·ASME 단품·피팅·형강"),
    }
    entry_icons = {
        "route-pipe": "icons/route_pipe.svg",
        "attach-flange": "icons/attach_flange.svg",
        "insert-valve": "icons/insert_valve.svg",
        "make": "icons/piping.svg",
    }
    entry_props = {
        "route-pipe": rp_props,
        "attach-flange": af_props,
        "insert-valve": iv_props,
        "make": mk_props,
    }

    part_source_prop = {
        "$ref": "#/$defs/part_source_opt",
        "title": ("Part Source" if is_en else "부품 생성 방식"),
        "description": (
            "Places .sc Family Table parts inside Piping_Library to keep the timeline clean, or falls back to hidden-history subassembly components."
            if is_en
            else "Piping_Library 서브어셈블리에 .sc 패밀리 테이블 부품을 배치해 트리를 정리합니다(권한 미허용/프리뷰 시 자동 폴백)."
        ),
    }

    new_entries = []
    mm_length_fields = {
        "gasket_gap",
        "flange_offset",
        "valve_offset",
        "pipe_length",
        "start_flange_offset",
        "end_flange_offset",
        "steel_length",
    }
    for ename in ["route-pipe", "attach-flange", "insert-valve", "make"]:
        eo = clone(orig_entries[ename])
        eo["slots"] = [
            {"kind": "menu", "name": "Plugins", "label": slot_titles[ename]},
            {"kind": "ribbon", "name": "Model", "label": slot_titles[ename], "model_group": False},
        ]
        eo["input_schema"]["x-solidcraft-icon"] = entry_icons[ename]
        eo["input_schema"]["x-solidcraft-field-order"] = "declared"
        eo["input_schema"]["x-solidcraft-sections"] = "collapsible"
        props = entry_props[ename]
        for fk in mm_length_fields:
            if fk in props and isinstance(props[fk], dict):
                props[fk]["unit"] = "mm"
        props["part_source"] = clone(part_source_prop)
        eo["input_schema"]["properties"] = props
        new_entries.append(eo)

    new_entries.append({
        "name": "refresh-bom",
        "kind": "command",
        "effect": "read",
        "slots": [],
        "input_schema": {
            "type": "object",
            "title": ("Refresh Piping BOM" if is_en else "배관·형강 BOM 새로고침"),
            "description": (
                "Reads active design measurements and updates the Piping & Steel BOM panel."
                if is_en
                else "활성 도면의 B-rep 치수와 중량을 집계해 배관·형강 BOM 패널을 갱신합니다."
            ),
            "properties": {},
        },
    })

    extra_cmds = [
        "component.list",
        "component.create",
        "component.activate",
        "component.hide_history",
        "component.insert_design",
        "component.metadata.set",
        "occurrence.copy",
        "occurrence.align",
        "plugin.preview",
        "document.inspect",
        "inspect.measure",
    ]
    cmds = list(orig_pj["runtime"]["commands"])
    for c in extra_cmds:
        if c not in cmds:
            cmds.append(c)

    perms = {
        "files": [{"name": "piping-lib", "read": True, "write": False}],
        "clock": False,
        "command_groups": ["file"],
    }

    ui_decl = {
        "ui_version": 1,
        "panels": [
            {
                "id": "piping-bom",
                "title": ("Piping & Steel BOM" if is_en else "배관·형강 BOM 요약"),
                "zones": ["right", "bottom"],
                "layout": {
                    "root": 0,
                    "nodes": [
                        {"widget": {"group": [1, 2, 3, 4]}},
                        {
                            "widget": {
                                "toolbar": [
                                    {
                                        "label": ("Refresh BOM" if is_en else "BOM 새로고침"),
                                        "icon": None,
                                        "entry": "refresh-bom",
                                    }
                                ]
                            }
                        },
                        {
                            "widget": {
                                "text": (
                                    "Live piping, fittings, flanges, valves & steel BOM summary"
                                    if is_en
                                    else "활성 도면의 배관 · 피팅 · 플랜지 · 밸브 · 형강 실시간 물량(BOM) 요약"
                                )
                            }
                        },
                        {
                            "widget": {
                                "form": {
                                    "bind": "/summary",
                                    "fields": [
                                        {
                                            "key": "design_name",
                                            "label": ("Active Design" if is_en else "활성 도면"),
                                            "kind": "text",
                                            "choices": [],
                                            "on_change": None,
                                        },
                                        {
                                            "key": "total_items",
                                            "label": ("Total Items" if is_en else "총 부재 수"),
                                            "kind": "number",
                                            "choices": [],
                                            "on_change": None,
                                        },
                                        {
                                            "key": "total_mass_kg",
                                            "label": ("Total Mass (kg)" if is_en else "총 중량 (kg)"),
                                            "kind": "number",
                                            "choices": [],
                                            "on_change": None,
                                        },
                                        {
                                            "key": "total_volume_cm3",
                                            "label": ("Total Volume (cm³)" if is_en else "총 체적 (cm³)"),
                                            "kind": "number",
                                            "choices": [],
                                            "on_change": None,
                                        },
                                    ],
                                }
                            }
                        },
                        {
                            "widget": {
                                "table": {
                                    "bind": "/bom",
                                    "row_id": "id",
                                    "columns": [
                                        {"key": "category", "label": ("Category" if is_en else "구분"), "unit": None},
                                        {"key": "name", "label": ("Part / Spec" if is_en else "품명 / 규격"), "unit": None},
                                        {"key": "qty", "label": ("Qty" if is_en else "수량"), "unit": None},
                                        {"key": "dims", "label": ("Dimensions (mm)" if is_en else "외형 치수 (mm)"), "unit": None},
                                        {"key": "mass_kg", "label": ("Mass (kg)" if is_en else "중량 (kg)"), "unit": None},
                                        {"key": "volume_cm3", "label": ("Volume (cm³)" if is_en else "체적 (cm³)"), "unit": None},
                                    ],
                                    "select": "single",
                                    "on_select": None,
                                    "on_edit": None,
                                }
                            }
                        },
                    ],
                },
            }
        ],
        "workspaces": [],
    }

    return {
        "id": orig_pj["id"],
        "name": orig_pj["name"],
        "version": "0.2.0",
        "min_host_version": "0.61.0",
        "updates": {"github": "nihaou/ks-asme-piping"},
        "description": orig_pj["description"],
        "capabilities": ["commands@0.2", "design@0.1", "ui@0.1"],
        "$defs": defs,
        "runtime": {
            "module": "piping.wasm",
            "ribbon_groups": [
                {
                    "label": ("Piping & Steel" if is_en else "배관·형강"),
                    "icon": "icons/piping.svg",
                    "entries": ["route-pipe", "attach-flange", "insert-valve", "make"],
                }
            ],
            "entries": new_entries,
            "commands": cmds,
            "limits": orig_pj["runtime"]["limits"],
            "permissions": perms,
            "listeners": [{"entry": "refresh-bom", "on": ["design.changed"]}],
            "ui": ui_decl,
        },
    }


def main():
    for fname, content in ICONS.items():
        ET.fromstring(content)
        (ICONS_DIR / fname).write_text(content, encoding="utf-8")
    print(f"Wrote & XML-validated {len(ICONS)} path-only 64x64 IFX-style SVG icons.")

    ko_orig = json.loads((ORIG_DIR / "plugin.json").read_text(encoding="utf-8"))
    en_orig = json.loads((ORIG_DIR / "plugin.en.json").read_text(encoding="utf-8"))

    ko_new = build_manifest(ko_orig, "ko")
    en_new = build_manifest(en_orig, "en")

    # Verify KO == EN structural parity
    def strip_text(obj):
        if isinstance(obj, dict):
            return {
                k: strip_text(v)
                for k, v in obj.items()
                if k not in ("title", "description", "name", "label", "text", "x-solidcraft-section")
            }
        if isinstance(obj, list):
            return [strip_text(x) for x in obj]
        return obj

    assert strip_text(ko_new) == strip_text(en_new), "KO/EN structural parity mismatch!"

    (PROJ_DIR / "plugin.json").write_text(
        json.dumps(ko_new, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    (PROJ_DIR / "plugin.en.json").write_text(
        json.dumps(en_new, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )

    ko_len = len(json.dumps(ko_new, ensure_ascii=False, separators=(",", ":")).encode("utf-8"))
    en_len = len(json.dumps(en_new, ensure_ascii=False, separators=(",", ":")).encode("utf-8"))
    print(f"Manifests updated (v0.2.0): KO={ko_len:,} B, EN={en_len:,} B (limit 131,072 B), parity OK!")


if __name__ == "__main__":
    main()
