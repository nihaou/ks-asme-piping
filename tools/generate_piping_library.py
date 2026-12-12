#!/usr/bin/env python3
"""
SolidCraft KS/ASME Piping & Structural Steel Family Table Generator (v0.6.0)
============================================================================
Reads `src/specs.rs` directly as the single source of truth and runs
`solidcraft-cli run <script.json> --save <out.sc>` to generate Creo-style
Configuration Family Table `.sc` files:

  piping-lib/
    pipes/pipe.sc                           (all KS & ASME DN/SCH rows + `L` param)
    fittings/elbow90_lr.sc                  (all DN15..DN600 x SCH rows)
    fittings/elbow90_sr.sc                  (all DN25..DN600 x SCH rows)
    fittings/elbow45_lr.sc                  (all DN15..DN600 x SCH rows)
    fittings/tee.sc                         (all DN15..DN600 x SCH rows)
    fittings/reducer_con.sc                 (parameterized concentric reducer)
    flanges/<std>_<rating>_<type>_<face>.sc (all DN15..DN600 rows per rating/type/facing)
    valves/gate.sc, ball.sc, globe.sc, check.sc, butterfly.sc
    steel/hbeam.sc, channel.sc, angle.sc, ipe.sc, shs.sc (all sizes + `L` param)
    library_index.json
"""

import argparse
import concurrent.futures
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import zipfile
from pathlib import Path

FINISH_PIPE = "starter.metal.carbon-steel-polished"
FINISH_FLANGE = "starter.metal.stainless-soft-satin"
FINISH_STEEL = "starter.metal.carbon-steel-polished"


def find_solidcraft_cli(explicit_path=None):
    if explicit_path and os.path.isfile(explicit_path):
        return explicit_path
    env_cli = os.environ.get("SOLIDCRAFT_CLI")
    if env_cli and os.path.isfile(env_cli):
        return env_cli
    which_cli = shutil.which("solidcraft-cli") or shutil.which("solidcraft-cli.exe")
    if which_cli:
        return which_cli
    candidates = [
        r"C:\Program Files\SolidCraft\solidcraft-cli.exe",
        os.path.expandvars(r"%LOCALAPPDATA%\Programs\SolidCraft\solidcraft-cli.exe"),
        os.path.expandvars(r"%LOCALAPPDATA%\SolidCraft\solidcraft-cli.exe"),
        "/usr/bin/solidcraft-cli",
        "/usr/local/bin/solidcraft-cli",
        "/opt/homebrew/bin/solidcraft-cli",
    ]
    for c in candidates:
        if os.path.isfile(c):
            return c
    return None


def fmt_mm(val: float) -> str:
    s = f"{val:.4f}".rstrip("0").rstrip(".")
    return f"{s} mm"


def parse_struct_blocks(txt: str, struct_name: str):
    blocks = []
    for body in re.findall(rf"{struct_name}\s*\{{(.*?)\}}", txt, re.S):
        if "pub " in body:
            continue
        row = {}
        # Standard enum
        m_std = re.search(r"std:\s*Standard::(Ks|Asme)", body)
        if m_std:
            row["std"] = "ks" if m_std.group(1) == "Ks" else "asme"
        # String fields
        for k, v in re.findall(r'([a-z0-9_]+):\s*"([^"]*)"', body):
            row[k] = v
        # Option<f64> fields
        for k, v in re.findall(r"([a-z0-9_]+):\s*Some\(([0-9]+(?:\.[0-9]+)?)\)", body):
            row[k] = float(v)
        for k in re.findall(r"([a-z0-9_]+):\s*None\b", body):
            row[k] = None
        # Numeric fields (skipping Option<f64> already handled)
        for k, v in re.findall(r"([a-z0-9_]+):\s*([0-9]+(?:\.[0-9]+)?)\s*(?:,|$)", body, re.M):
            if k not in row:
                row[k] = float(v)
        blocks.append(row)
    return blocks


def parse_all_specs(specs_path: Path):
    txt = specs_path.read_text(encoding="utf-8")
    return {
        "pipes": parse_struct_blocks(txt, "PipeSpec"),
        "flanges": parse_struct_blocks(txt, "FlangeSpec"),
        "fittings": parse_struct_blocks(txt, "FittingSpec"),
        "valves": parse_struct_blocks(txt, "ValveSpec"),
        "hbeams": parse_struct_blocks(txt, "HBeamSpec"),
        "channels": parse_struct_blocks(txt, "ChannelSpec"),
        "angles": parse_struct_blocks(txt, "AngleSpec"),
        "ipes": parse_struct_blocks(txt, "IpeSpec"),
        "sq_tubes": parse_struct_blocks(txt, "SqTubeSpec"),
    }


def append_steel_finish(cmds: list, body_name: str, appearance: str):
    cmds.append({"command": "material.assign", "params": {"bodies": [body_name], "material": "Steel"}})
    cmds.append({"command": "appearance.assign", "params": {"bodies": [body_name], "appearance": appearance}})


def make_pipe_script(pipes: list):
    d0 = next(p for p in pipes if p["std"] == "ks" and int(p["dn"]) == 50 and p["sch"] == "SPP")
    d0_id = max(0.5, d0["od"] - 2.0 * d0["wt"])
    cmds = [
        {"command": "parameters.add", "params": {"name": "od", "expression": fmt_mm(d0["od"])}},
        {"command": "parameters.add", "params": {"name": "id", "expression": fmt_mm(d0_id)}},
        {"command": "parameters.add", "params": {"name": "L", "expression": "1000 mm"}},
        {"command": "sketch.create", "params": {"plane": "XY", "name": "PipeSk"}},
        {"command": "sketch.circle.center", "params": {"center": [0, 0], "radius": "od / 2"}},
        {"command": "sketch.circle.center", "params": {"center": [0, 0], "radius": "id / 2"}},
        {"command": "sketch.finish", "params": {}},
        {"command": "solid.extrude", "params": {"distance": "L", "operation": "new", "body_name": "PipeBody", "name": "PipeExtrude"}},
    ]
    append_steel_finish(cmds, "PipeBody", FINISH_PIPE)
    cmds.append({"command": "config.configure", "params": {"params": ["od", "id"]}})
    rows = []
    seen = set()
    for p in pipes:
        rname = f"{p['std'].upper()}_{p['sch']}_DN{int(p['dn'])}"
        if rname in seen:
            continue
        seen.add(rname)
        rows.append(rname)
        pid = max(0.5, p["od"] - 2.0 * p["wt"])
        cmds.append({
            "command": "config.row",
            "params": {"name": rname, "values": {"param:od": fmt_mm(p["od"]), "param:id": fmt_mm(pid)}},
        })
    cmds.append({"command": "config.activate", "params": {"row": "KS_SPP_DN50"}})
    return {"commands": cmds}, rows


def make_elbow_script(pipes: list, fittings: list, angle_deg: int, rad_kind: str):
    fit_by_dn = {int(f["dn"]): f for f in fittings}
    valid_rows = []
    for p in pipes:
        dn = int(p["dn"])
        ft = fit_by_dn.get(dn)
        if not ft:
            continue
        r_bend = ft["lr_radius"] if rad_kind == "lr" else ft.get("sr_radius")
        if r_bend is None:
            continue
        pid = max(0.5, p["od"] - 2.0 * p["wt"])
        rname = f"{p['std'].upper()}_{p['sch']}_DN{dn}"
        valid_rows.append((rname, p["od"], pid, r_bend))

    d0 = next(r for r in valid_rows if r[0] == "KS_SPP_DN50")
    bname = f"Elbow{angle_deg}_{rad_kind.upper()}"
    cmds = [
        {"command": "parameters.add", "params": {"name": "od", "expression": fmt_mm(d0[1])}},
        {"command": "parameters.add", "params": {"name": "id", "expression": fmt_mm(d0[2])}},
        {"command": "parameters.add", "params": {"name": "r_bend", "expression": fmt_mm(d0[3])}},
        {"command": "sketch.create", "params": {"plane": "XY", "name": "ElbowSk"}},
        {"command": "sketch.circle.center", "params": {"center": ["r_bend", "0 mm"], "radius": "od / 2"}},
        {"command": "sketch.circle.center", "params": {"center": ["r_bend", "0 mm"], "radius": "id / 2"}},
        {"command": "sketch.finish", "params": {}},
        {"command": "solid.revolve", "params": {"axis": "Y", "angle": f"{angle_deg} deg", "operation": "new", "body_name": bname, "name": "ElbowBody"}},
    ]
    append_steel_finish(cmds, bname, FINISH_PIPE)
    cmds.append({"command": "config.configure", "params": {"params": ["od", "id", "r_bend"]}})
    rows = []
    seen = set()
    for rname, od, pid, r_bend in valid_rows:
        if rname in seen:
            continue
        seen.add(rname)
        rows.append(rname)
        cmds.append({
            "command": "config.row",
            "params": {"name": rname, "values": {"param:od": fmt_mm(od), "param:id": fmt_mm(pid), "param:r_bend": fmt_mm(r_bend)}},
        })
    cmds.append({"command": "config.activate", "params": {"row": "KS_SPP_DN50"}})
    return {"commands": cmds}, rows


def make_tee_script(pipes: list, fittings: list):
    fit_by_dn = {int(f["dn"]): f for f in fittings}
    valid_rows = []
    for p in pipes:
        dn = int(p["dn"])
        ft = fit_by_dn.get(dn)
        if not ft:
            continue
        pid = max(0.5, p["od"] - 2.0 * p["wt"])
        rname = f"{p['std'].upper()}_{p['sch']}_DN{dn}"
        valid_rows.append((rname, p["od"], pid, ft["tee_c"]))

    d0 = next(r for r in valid_rows if r[0] == "KS_SPP_DN50")
    bname = "EqualTee"
    cmds = [
        {"command": "parameters.add", "params": {"name": "od", "expression": fmt_mm(d0[1])}},
        {"command": "parameters.add", "params": {"name": "id", "expression": fmt_mm(d0[2])}},
        {"command": "parameters.add", "params": {"name": "c", "expression": fmt_mm(d0[3])}},
        {"command": "solid.cylinder", "params": {"diameter": "od", "height": "2 * c", "base": ["0 mm", "0 mm", "-c"], "axis": "Z", "operation": "new", "body_name": bname, "name": "RunOuter"}},
        {"command": "solid.cylinder", "params": {"diameter": "od", "height": "c", "base": [0, 0, 0], "axis": "X", "operation": "join", "targets": [bname], "name": "BranchOuter"}},
        {"command": "solid.cylinder", "params": {"diameter": "id", "height": "2 * c + 4 mm", "base": ["0 mm", "0 mm", "-c - 2 mm"], "axis": "Z", "operation": "cut", "targets": [bname], "name": "RunBore"}},
        {"command": "solid.cylinder", "params": {"diameter": "id", "height": "c + 2 mm", "base": [0, 0, 0], "axis": "X", "operation": "cut", "targets": [bname], "name": "BranchBore"}},
    ]
    append_steel_finish(cmds, bname, FINISH_PIPE)
    cmds.append({"command": "config.configure", "params": {"params": ["od", "id", "c"]}})
    rows = []
    seen = set()
    for rname, od, pid, c in valid_rows:
        if rname in seen:
            continue
        seen.add(rname)
        rows.append(rname)
        cmds.append({
            "command": "config.row",
            "params": {"name": rname, "values": {"param:od": fmt_mm(od), "param:id": fmt_mm(pid), "param:c": fmt_mm(c)}},
        })
    cmds.append({"command": "config.activate", "params": {"row": "KS_SPP_DN50"}})
    return {"commands": cmds}, rows


def make_reducer_script():
    bname = "ConcentricReducer"
    cmds = [
        {"command": "parameters.add", "params": {"name": "od1", "expression": "60.5 mm"}},
        {"command": "parameters.add", "params": {"name": "id1", "expression": "52.9 mm"}},
        {"command": "parameters.add", "params": {"name": "od2", "expression": "48.6 mm"}},
        {"command": "parameters.add", "params": {"name": "id2", "expression": "41.6 mm"}},
        {"command": "parameters.add", "params": {"name": "h_tot", "expression": "76 mm"}},
        {"command": "parameters.add", "params": {"name": "t_end", "expression": "11.4 mm"}},
        {"command": "sketch.create", "params": {"plane": "YZ", "name": "RedSk"}},
        {"command": "sketch.line", "params": {"points": [
            ["id1 / 2", "0 mm"],
            ["od1 / 2", "0 mm"],
            ["od1 / 2", "t_end"],
            ["od2 / 2", "h_tot - t_end"],
            ["od2 / 2", "h_tot"],
            ["id2 / 2", "h_tot"],
            ["id2 / 2", "h_tot - t_end"],
            ["id1 / 2", "t_end"],
            ["id1 / 2", "0 mm"],
        ]}},
        {"command": "sketch.finish", "params": {}},
        {"command": "solid.revolve", "params": {"axis": "Z", "operation": "new", "body_name": bname, "name": "RedBody"}},
    ]
    append_steel_finish(cmds, bname, FINISH_PIPE)
    cmds.extend([
        {"command": "config.configure", "params": {"params": ["od1", "id1", "od2", "id2", "h_tot", "t_end"]}},
        {"command": "config.row", "params": {"name": "Default", "values": {
            "param:od1": "60.5 mm", "param:id1": "52.9 mm", "param:od2": "48.6 mm",
            "param:id2": "41.6 mm", "param:h_tot": "76 mm", "param:t_end": "11.4 mm",
        }}},
        {"command": "config.activate", "params": {"row": "Default"}},
    ])
    return {"commands": cmds}, ["Default"]


def make_flange_script(group_specs: list, std: str, rating: str, ftype: str, facing: str):
    is_rf = (facing == "rf")
    bname = f"Flange_{std.upper()}_{rating}_{ftype.upper()}_{facing.upper()}"

    def raw_so_z_end(sp):
        rf_h = sp["rf_h"] if is_rf else 0.0
        z_rf = rf_h
        z_back = sp["tf"] if std == "ks" else (rf_h + sp["tf"])
        y_so = sp["y_so"]
        if std == "ks":
            return max(y_so, z_back), z_back
        elif sp["rating"] in ("CL150", "CL300"):
            return (y_so if is_rf else max(y_so - sp["rf_h"], z_back)), z_back
        else:
            return z_rf + y_so, z_back

    # KS 10K SOP 평판 플랜지(y_so == tf)는 허브가 없으므로 불필요한 0.5mm 돌출 없이 정확한 tf 두께로 생성
    so_has_hub = (
        ftype == "so"
        and any(raw_so_z_end(sp)[0] > raw_so_z_end(sp)[1] + 0.05 for sp in group_specs)
    )

    def flange_vals(sp):
        rf_h = sp["rf_h"] if is_rf else 0.0
        if std == "ks":
            z_rf, z_back = rf_h, sp["tf"]
        else:
            z_rf, z_back = rf_h, rf_h + sp["tf"]

        if ftype == "so":
            z_end, _ = raw_so_z_end(sp)
            hub_x = sp.get("hub_x") or (sp["od"] * 0.55)
            bore = sp["bore_so"]
            vals = {
                "od": sp["od"], "z_rf": z_rf, "z_back": z_back,
                "rf_od": sp["rf_od"] if is_rf else sp["od"],
                "bore": bore, "pcd": sp["pcd"], "hd": sp["bolt_hole_d"],
                "n_bolts": int(sp["bolt_qty"]),
            }
            if so_has_hub:
                vals["hub_x"] = hub_x
                vals["z_end"] = max(z_end, z_back + 0.5)
            return vals
        elif ftype == "wn":
            y_wn = sp["y_wn"]
            hub_x = sp["hub_x"]
            neck_ah = sp["neck_ah"]
            hub_h = sp.get("hub_h") or ((y_wn - sp["tf"]) * 0.65)
            if sp["rating"] in ("CL150", "CL300"):
                z_end = y_wn if is_rf else max(y_wn - sp["rf_h"], z_back)
            else:
                z_end = z_rf + y_wn
            z_taper = min(z_back + hub_h, z_end - 1.0)
            return {
                "od": sp["od"], "z_rf": z_rf, "z_back": z_back,
                "rf_od": sp["rf_od"] if is_rf else sp["od"],
                "hub_x": hub_x, "neck_ah": neck_ah,
                "z_taper": max(z_taper, z_back + 0.5),
                "z_end": max(z_end, z_back + 2.0),
                "bore": sp["bore_wn"], "pcd": sp["pcd"], "hd": sp["bolt_hole_d"],
                "n_bolts": int(sp["bolt_qty"]),
            }
        else:  # bl
            return {
                "od": sp["od"], "z_rf": z_rf, "z_back": z_back,
                "rf_od": sp["rf_od"] if is_rf else sp["od"],
                "pcd": sp["pcd"], "hd": sp["bolt_hole_d"],
                "n_bolts": int(sp["bolt_qty"]),
            }

    d0_sp = next((s for s in group_specs if int(s["dn"]) == 50), group_specs[len(group_specs) // 2])
    d0 = flange_vals(d0_sp)
    default_row = f"DN{int(d0_sp['dn'])}"

    cmds = [
        {"command": "parameters.add", "params": {"name": "od", "expression": fmt_mm(d0["od"])}},
        {"command": "parameters.add", "params": {"name": "z_rf", "expression": fmt_mm(d0["z_rf"])}},
        {"command": "parameters.add", "params": {"name": "z_back", "expression": fmt_mm(d0["z_back"])}},
        {"command": "parameters.add", "params": {"name": "rf_od", "expression": fmt_mm(d0["rf_od"])}},
        {"command": "parameters.add", "params": {"name": "pcd", "expression": fmt_mm(d0["pcd"])}},
        {"command": "parameters.add", "params": {"name": "hd", "expression": fmt_mm(d0["hd"])}},
        {"command": "parameters.add", "params": {"name": "n_bolts", "expression": str(d0["n_bolts"]), "unit": ""}},
    ]
    if ftype in ("so", "wn"):
        cmds.append({"command": "parameters.add", "params": {"name": "bore", "expression": fmt_mm(d0["bore"])}})
    if (ftype == "so" and so_has_hub) or ftype == "wn":
        cmds.extend([
            {"command": "parameters.add", "params": {"name": "hub_x", "expression": fmt_mm(d0["hub_x"])}},
            {"command": "parameters.add", "params": {"name": "z_end", "expression": fmt_mm(d0["z_end"])}},
        ])
    if ftype == "wn":
        cmds.extend([
            {"command": "parameters.add", "params": {"name": "neck_ah", "expression": fmt_mm(d0["neck_ah"])}},
            {"command": "parameters.add", "params": {"name": "z_taper", "expression": fmt_mm(d0["z_taper"])}},
        ])

    if ftype == "so":
        if so_has_hub:
            pts = [
                ["bore / 2", "0 mm"],
                ["rf_od / 2", "0 mm"] if is_rf else None,
                ["rf_od / 2", "z_rf"] if is_rf else ["od / 2", "0 mm"],
                ["od / 2", "z_rf"] if is_rf else None,
                ["od / 2", "z_back"],
                ["hub_x / 2", "z_back"],
                ["hub_x / 2", "z_end"],
                ["bore / 2", "z_end"],
                ["bore / 2", "0 mm"],
            ]
        else:
            pts = [
                ["bore / 2", "0 mm"],
                ["rf_od / 2", "0 mm"] if is_rf else None,
                ["rf_od / 2", "z_rf"] if is_rf else ["od / 2", "0 mm"],
                ["od / 2", "z_rf"] if is_rf else None,
                ["od / 2", "z_back"],
                ["bore / 2", "z_back"],
                ["bore / 2", "0 mm"],
            ]
    elif ftype == "wn":
        pts = [
            ["bore / 2", "0 mm"],
            ["rf_od / 2", "0 mm"] if is_rf else None,
            ["rf_od / 2", "z_rf"] if is_rf else ["od / 2", "0 mm"],
            ["od / 2", "z_rf"] if is_rf else None,
            ["od / 2", "z_back"],
            ["hub_x / 2", "z_back"],
            ["neck_ah / 2", "z_taper"],
            ["neck_ah / 2", "z_end"],
            ["bore / 2", "z_end"],
            ["bore / 2", "0 mm"],
        ]
    else:  # bl
        pts = [
            ["0 mm", "0 mm"],
            ["rf_od / 2", "0 mm"] if is_rf else None,
            ["rf_od / 2", "z_rf"] if is_rf else ["od / 2", "0 mm"],
            ["od / 2", "z_rf"] if is_rf else None,
            ["od / 2", "z_back"],
            ["0 mm", "z_back"],
            ["0 mm", "0 mm"],
        ]
    pts = [pt for pt in pts if pt is not None]

    cmds.extend([
        {"command": "sketch.create", "params": {"plane": "YZ", "name": "FlangeProf"}},
        {"command": "sketch.line", "params": {"points": pts}},
        {"command": "sketch.finish", "params": {}},
        {"command": "solid.revolve", "params": {"axis": "Z", "operation": "new", "body_name": bname, "name": "FlangeRev"}},
        {"command": "sketch.create", "params": {"plane": "XY", "offset": -1.0, "name": "HoleSk"}},
        {"command": "sketch.circle.center", "params": {
            "center": ["(pcd / 2) * cos(180 deg / n_bolts)", "(pcd / 2) * sin(180 deg / n_bolts)"],
            "radius": "hd / 2",
        }},
        {"command": "sketch.finish", "params": {}},
        {"command": "solid.extrude", "params": {"distance": "z_back + 2 mm", "operation": "cut", "targets": [bname], "name": "SeedHole"}},
        {"command": "solid.pattern.circular", "params": {"features": ["SeedHole"], "axis": "Z", "count": "n_bolts", "angle": "360 deg", "name": "BoltHoles"}},
    ])
    append_steel_finish(cmds, bname, FINISH_FLANGE)

    param_names = ["od", "z_rf", "z_back", "rf_od", "pcd", "hd", "n_bolts"]
    if ftype in ("so", "wn"):
        param_names.append("bore")
    if (ftype == "so" and so_has_hub) or ftype == "wn":
        param_names.extend(["hub_x", "z_end"])
    if ftype == "wn":
        param_names.extend(["neck_ah", "z_taper"])
    cmds.append({"command": "config.configure", "params": {"params": param_names}})

    rows = []
    for sp in group_specs:
        rname = f"DN{int(sp['dn'])}"
        rows.append(rname)
        v = flange_vals(sp)
        row_vals = {
            "param:od": fmt_mm(v["od"]),
            "param:z_rf": fmt_mm(v["z_rf"]),
            "param:z_back": fmt_mm(v["z_back"]),
            "param:rf_od": fmt_mm(v["rf_od"]),
            "param:pcd": fmt_mm(v["pcd"]),
            "param:hd": fmt_mm(v["hd"]),
            "param:n_bolts": str(v["n_bolts"]),
        }
        if ftype in ("so", "wn"):
            row_vals["param:bore"] = fmt_mm(v["bore"])
        if (ftype == "so" and so_has_hub) or ftype == "wn":
            row_vals["param:hub_x"] = fmt_mm(v["hub_x"])
            row_vals["param:z_end"] = fmt_mm(v["z_end"])
        if ftype == "wn":
            row_vals["param:neck_ah"] = fmt_mm(v["neck_ah"])
            row_vals["param:z_taper"] = fmt_mm(v["z_taper"])
        cmds.append({"command": "config.row", "params": {"name": rname, "values": row_vals}})

    cmds.append({"command": "config.activate", "params": {"row": default_row}})
    return {"commands": cmds}, rows


def make_valve_script(vtype: str, valves: list, flanges: list, pipes: list):
    valve_by_dn = {int(v["dn"]): v for v in valves}
    default_pipe = {}
    for p in pipes:
        key = (p["std"], int(p["dn"]))
        if (p["std"] == "ks" and p["sch"] == "SPP") or (p["std"] == "asme" and p["sch"] == "40"):
            default_pipe[key] = p
        elif key not in default_pipe:
            default_pipe[key] = p

    def clamp(val, lo, hi):
        return max(lo, min(hi, val))

    valid_rows = []
    for fl in flanges:
        dn = int(fl["dn"])
        vs = valve_by_dn.get(dn)
        ps = default_pipe.get((fl["std"], dn))
        if not vs or not ps:
            continue
        ftf = vs[f"l_{vtype}"]
        pipe_od = ps["od"]
        pipe_id = max(0.5, ps["od"] - 2.0 * ps["wt"])
        flange_od = fl["od"]
        body_r = max(18.0, pipe_od * 0.65)
        rname = f"{fl['std'].upper()}_{fl['rating']}_DN{dn}"
        if vtype == "butterfly":
            wafer_od = min(fl["pcd"] - fl["bolt_hole_d"] - 2.0, max(fl["rf_od"], pipe_od + 24.0))
            wafer_od = max(wafer_od, pipe_id + 8.0)
            neck_r = clamp(pipe_od * 0.22, 8.0, max(10.0, ftf * 0.30))
            neck_x0 = wafer_od * 0.42
            neck_h = clamp(flange_od * 0.35, 24.0, 95.0)
            lever_len = clamp(flange_od * 0.95, 90.0, 360.0)
            lever_hw = clamp(neck_r * 0.72, 6.0, 18.0)
            lever_t = clamp(neck_r * 0.65, 6.0, 16.0)
            valid_rows.append((rname, {
                "ftf": ftf, "od": wafer_od, "bore": pipe_id,
                "neck_r": neck_r, "neck_x0": neck_x0, "neck_h": neck_h,
                "lever_len": lever_len, "lever_hw": lever_hw, "lever_t": lever_t,
            }))
        else:
            tf = max(8.0, min(fl["tf"], ftf * 0.25))
            body_len = max(10.0, ftf - 2.0 * tf)
            neck_od = min(max(fl["rf_od"], pipe_od + 12.0), pipe_od * 1.18)
            bulge_od = max(neck_od + 4.0, min(fl["pcd"] - fl["bolt_hole_d"] - 4.0, pipe_od * 1.48))
            collar_l = max(12.0, min(120.0, body_len * 0.45))
            row = {
                "ftf": ftf, "od": flange_od, "tf": tf, "bore": pipe_id,
                "neck_od": neck_od, "bulge_od": bulge_od, "collar_l": collar_l,
                "pcd": fl["pcd"], "hd": fl["bolt_hole_d"], "n_bolts": int(fl["bolt_qty"]),
            }
            if vtype in ("gate", "globe"):
                bonnet_r = clamp(pipe_od * 0.42, 14.0, max(16.0, ftf * 0.24))
                bonnet_x0 = body_r * 0.55
                bonnet_h = clamp(flange_od * 0.45, 28.0, 140.0)
                stem_r = clamp(pipe_od * 0.13, 5.0, 22.0)
                stem_h = clamp(flange_od * 0.36, 24.0, 130.0)
                wheel_r = clamp(flange_od * 0.56, 42.0, 220.0)
                wheel_t = clamp(wheel_r * 0.16, 7.0, 24.0)
                spoke_w = max(5.0, wheel_t * 0.65)
                row.update({
                    "bonnet_r": bonnet_r, "bonnet_x0": bonnet_x0, "bonnet_h": bonnet_h,
                    "stem_r": stem_r, "stem_h": stem_h, "wheel_r": wheel_r,
                    "wheel_t": wheel_t, "spoke_w": spoke_w,
                })
            elif vtype == "ball":
                neck_r = clamp(pipe_od * 0.22, 8.0, max(10.0, ftf * 0.22))
                neck_x0 = body_r * 0.62
                neck_h = clamp(flange_od * 0.35, 24.0, 95.0)
                lever_len = clamp(flange_od * 0.95, 90.0, 360.0)
                lever_hw = clamp(neck_r * 0.72, 6.0, 18.0)
                lever_t = clamp(neck_r * 0.65, 6.0, 16.0)
                row.update({
                    "neck_r": neck_r, "neck_x0": neck_x0, "neck_h": neck_h,
                    "lever_len": lever_len, "lever_hw": lever_hw, "lever_t": lever_t,
                })
            else:  # check
                cap_r = clamp(pipe_od * 0.52, 18.0, max(20.0, ftf * 0.28))
                cap_x0 = body_r * 0.65
                cap_h = clamp(flange_od * 0.22, 16.0, 55.0)
                row.update({"cap_r": cap_r, "cap_x0": cap_x0, "cap_h": cap_h})
            valid_rows.append((rname, row))

    d0_name, d0 = next((r for r in valid_rows if r[0] == "KS_10K_DN50"), valid_rows[0])
    bname = f"Valve_{vtype}"

    if vtype == "butterfly":
        cmds = [
            {"command": "parameters.add", "params": {"name": "ftf", "expression": fmt_mm(d0["ftf"])}},
            {"command": "parameters.add", "params": {"name": "od", "expression": fmt_mm(d0["od"])}},
            {"command": "parameters.add", "params": {"name": "bore", "expression": fmt_mm(d0["bore"])}},
            {"command": "parameters.add", "params": {"name": "neck_r", "expression": fmt_mm(d0["neck_r"])}},
            {"command": "parameters.add", "params": {"name": "neck_x0", "expression": fmt_mm(d0["neck_x0"])}},
            {"command": "parameters.add", "params": {"name": "neck_h", "expression": fmt_mm(d0["neck_h"])}},
            {"command": "parameters.add", "params": {"name": "lever_len", "expression": fmt_mm(d0["lever_len"])}},
            {"command": "parameters.add", "params": {"name": "lever_hw", "expression": fmt_mm(d0["lever_hw"])}},
            {"command": "parameters.add", "params": {"name": "lever_t", "expression": fmt_mm(d0["lever_t"])}},
            {"command": "sketch.create", "params": {"plane": "YZ", "name": "WaferSk"}},
            {"command": "sketch.line", "params": {"points": [
                ["bore / 2", "-ftf / 2"], ["od / 2", "-ftf / 2"],
                ["od / 2", "ftf / 2"], ["bore / 2", "ftf / 2"], ["bore / 2", "-ftf / 2"],
            ]}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.revolve", "params": {"axis": "Z", "operation": "new", "body_name": bname, "name": "WaferBody"}},
            # 스템 넥 (+X 방향)
            {"command": "sketch.create", "params": {"plane": "YZ", "offset": "neck_x0", "name": "NeckSk"}},
            {"command": "sketch.circle.center", "params": {"center": [0, 0], "radius": "neck_r"}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.extrude", "params": {"distance": "neck_h", "operation": "join", "targets": [bname], "name": "StemNeck"}},
            # 레버 핸들 (+Z 배관 진행 방향)
            {"command": "sketch.create", "params": {"plane": "YZ", "offset": "neck_x0 + neck_h - 1 mm", "name": "LeverSk"}},
            {"command": "sketch.line", "params": {"points": [
                ["-lever_hw", "-neck_r"],
                ["lever_hw", "-neck_r"],
                ["lever_hw * 0.85", "lever_len"],
                ["-lever_hw * 0.85", "lever_len"],
                ["-lever_hw", "-neck_r"],
            ]}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.extrude", "params": {"distance": "lever_t", "operation": "join", "targets": [bname], "name": "LeverHandle"}},
        ]
        append_steel_finish(cmds, bname, FINISH_PIPE)
        pnames = ["ftf", "od", "bore", "neck_r", "neck_x0", "neck_h", "lever_len", "lever_hw", "lever_t"]
        cmds.append({"command": "config.configure", "params": {"params": pnames}})
        rows = []
        seen = set()
        for rname, v in valid_rows:
            if rname in seen:
                continue
            seen.add(rname)
            rows.append(rname)
            cmds.append({"command": "config.row", "params": {"name": rname, "values": {
                f"param:{k}": fmt_mm(v[k]) for k in pnames
            }}})
        cmds.append({"command": "config.activate", "params": {"row": d0_name}})
        return {"commands": cmds}, rows

    if vtype in ("globe", "ball"):
        prof_pts = [
            ["bore / 2", "-ftf / 2"],
            ["od / 2", "-ftf / 2"],
            ["od / 2", "-ftf / 2 + tf"],
            ["neck_od / 2", "-ftf / 2 + tf"],
            ["bulge_od / 2", "0 mm"],
            ["neck_od / 2", "ftf / 2 - tf"],
            ["od / 2", "ftf / 2 - tf"],
            ["od / 2", "ftf / 2"],
            ["bore / 2", "ftf / 2"],
            ["bore / 2", "-ftf / 2"],
        ]
    else:  # gate / check
        prof_pts = [
            ["bore / 2", "-ftf / 2"],
            ["od / 2", "-ftf / 2"],
            ["od / 2", "-ftf / 2 + tf"],
            ["neck_od / 2", "-ftf / 2 + tf"],
            ["neck_od / 2", "-collar_l / 2"],
            ["bulge_od / 2", "-collar_l / 2"],
            ["bulge_od / 2", "collar_l / 2"],
            ["neck_od / 2", "collar_l / 2"],
            ["neck_od / 2", "ftf / 2 - tf"],
            ["od / 2", "ftf / 2 - tf"],
            ["od / 2", "ftf / 2"],
            ["bore / 2", "ftf / 2"],
            ["bore / 2", "-ftf / 2"],
        ]

    cmds = [
        {"command": "parameters.add", "params": {"name": "ftf", "expression": fmt_mm(d0["ftf"])}},
        {"command": "parameters.add", "params": {"name": "od", "expression": fmt_mm(d0["od"])}},
        {"command": "parameters.add", "params": {"name": "tf", "expression": fmt_mm(d0["tf"])}},
        {"command": "parameters.add", "params": {"name": "bore", "expression": fmt_mm(d0["bore"])}},
        {"command": "parameters.add", "params": {"name": "neck_od", "expression": fmt_mm(d0["neck_od"])}},
        {"command": "parameters.add", "params": {"name": "bulge_od", "expression": fmt_mm(d0["bulge_od"])}},
        {"command": "parameters.add", "params": {"name": "collar_l", "expression": fmt_mm(d0["collar_l"])}},
        {"command": "parameters.add", "params": {"name": "pcd", "expression": fmt_mm(d0["pcd"])}},
        {"command": "parameters.add", "params": {"name": "hd", "expression": fmt_mm(d0["hd"])}},
        {"command": "parameters.add", "params": {"name": "n_bolts", "expression": str(d0["n_bolts"]), "unit": ""}},
    ]
    extra_mm_params = []
    if vtype in ("gate", "globe"):
        extra_mm_params = ["bonnet_r", "bonnet_x0", "bonnet_h", "stem_r", "stem_h", "wheel_r", "wheel_t", "spoke_w"]
    elif vtype == "ball":
        extra_mm_params = ["neck_r", "neck_x0", "neck_h", "lever_len", "lever_hw", "lever_t"]
    else:
        extra_mm_params = ["cap_r", "cap_x0", "cap_h"]
    for k in extra_mm_params:
        cmds.append({"command": "parameters.add", "params": {"name": k, "expression": fmt_mm(d0[k])}})

    cmds.extend([
        {"command": "sketch.create", "params": {"plane": "YZ", "name": "ValveSk"}},
        {"command": "sketch.line", "params": {"points": prof_pts}},
        {"command": "sketch.finish", "params": {}},
        {"command": "solid.revolve", "params": {"axis": "Z", "operation": "new", "body_name": bname, "name": "ValveBody"}},
        {"command": "sketch.create", "params": {"plane": "XY", "offset": "-ftf / 2 - 2 mm", "name": "HoleSk"}},
        {"command": "sketch.circle.center", "params": {
            "center": ["(pcd / 2) * cos(180 deg / n_bolts)", "(pcd / 2) * sin(180 deg / n_bolts)"],
            "radius": "hd / 2",
        }},
        {"command": "sketch.finish", "params": {}},
        {"command": "solid.extrude", "params": {"distance": "ftf + 4 mm", "operation": "cut", "targets": [bname], "name": "SeedHole"}},
        {"command": "solid.pattern.circular", "params": {"features": ["SeedHole"], "axis": "Z", "count": "n_bolts", "angle": "360 deg", "name": "BoltHoles"}},
    ])

    # 밸브 조작부 (+X 방향: place_at_frame의 stem_dir에 자동 정렬)
    if vtype in ("gate", "globe"):
        cmds.extend([
            {"command": "sketch.create", "params": {"plane": "YZ", "offset": "bonnet_x0", "name": "BonnetSk"}},
            {"command": "sketch.circle.center", "params": {"center": [0, 0], "radius": "bonnet_r"}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.extrude", "params": {"distance": "bonnet_h", "operation": "join", "targets": [bname], "name": "Bonnet"}},
            {"command": "sketch.create", "params": {"plane": "YZ", "offset": "bonnet_x0 + bonnet_h - 1 mm", "name": "StemSk"}},
            {"command": "sketch.circle.center", "params": {"center": [0, 0], "radius": "stem_r"}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.extrude", "params": {"distance": "stem_h + 1 mm", "operation": "join", "targets": [bname], "name": "Stem"}},
            {"command": "sketch.create", "params": {"plane": "YZ", "offset": "bonnet_x0 + bonnet_h + stem_h - wheel_t / 2", "name": "HubSk"}},
            {"command": "sketch.circle.center", "params": {"center": [0, 0], "radius": "stem_r * 1.9"}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.extrude", "params": {"distance": "wheel_t * 1.15", "operation": "join", "targets": [bname], "name": "WheelHub"}},
            {"command": "sketch.create", "params": {"plane": "YZ", "offset": "bonnet_x0 + bonnet_h + stem_h - spoke_w / 2", "name": "SpokeASk"}},
            {"command": "sketch.line", "params": {"points": [
                ["-spoke_w / 2", "-wheel_r + wheel_t * 0.45"],
                ["spoke_w / 2", "-wheel_r + wheel_t * 0.45"],
                ["spoke_w / 2", "wheel_r - wheel_t * 0.45"],
                ["-spoke_w / 2", "wheel_r - wheel_t * 0.45"],
                ["-spoke_w / 2", "-wheel_r + wheel_t * 0.45"],
            ]}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.extrude", "params": {"distance": "spoke_w", "operation": "join", "targets": [bname], "name": "SpokeA"}},
            {"command": "sketch.create", "params": {"plane": "YZ", "offset": "bonnet_x0 + bonnet_h + stem_h - spoke_w / 2", "name": "SpokeBSk"}},
            {"command": "sketch.line", "params": {"points": [
                ["-wheel_r + wheel_t * 0.45", "-spoke_w / 2"],
                ["wheel_r - wheel_t * 0.45", "-spoke_w / 2"],
                ["wheel_r - wheel_t * 0.45", "spoke_w / 2"],
                ["-wheel_r + wheel_t * 0.45", "spoke_w / 2"],
                ["-wheel_r + wheel_t * 0.45", "-spoke_w / 2"],
            ]}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.extrude", "params": {"distance": "spoke_w", "operation": "join", "targets": [bname], "name": "SpokeB"}},
            {"command": "sketch.create", "params": {"plane": "YZ", "offset": "bonnet_x0 + bonnet_h + stem_h - wheel_t / 2", "name": "RimSk"}},
            {"command": "sketch.circle.center", "params": {"center": [0, 0], "radius": "wheel_r"}},
            {"command": "sketch.circle.center", "params": {"center": [0, 0], "radius": "wheel_r - wheel_t"}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.extrude", "params": {"distance": "wheel_t", "operation": "join", "targets": [bname], "name": "WheelRim"}},
        ])
    elif vtype == "ball":
        cmds.extend([
            {"command": "sketch.create", "params": {"plane": "YZ", "offset": "neck_x0", "name": "NeckSk"}},
            {"command": "sketch.circle.center", "params": {"center": [0, 0], "radius": "neck_r"}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.extrude", "params": {"distance": "neck_h", "operation": "join", "targets": [bname], "name": "StemNeck"}},
            {"command": "sketch.create", "params": {"plane": "YZ", "offset": "neck_x0 + neck_h - 1 mm", "name": "LeverSk"}},
            {"command": "sketch.line", "params": {"points": [
                ["-lever_hw", "-neck_r"],
                ["lever_hw", "-neck_r"],
                ["lever_hw * 0.85", "lever_len"],
                ["-lever_hw * 0.85", "lever_len"],
                ["-lever_hw", "-neck_r"],
            ]}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.extrude", "params": {"distance": "lever_t", "operation": "join", "targets": [bname], "name": "LeverHandle"}},
        ])
    else:  # check
        cmds.extend([
            {"command": "sketch.create", "params": {"plane": "YZ", "offset": "cap_x0", "name": "CapSk"}},
            {"command": "sketch.circle.center", "params": {"center": [0, 0], "radius": "cap_r"}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.extrude", "params": {"distance": "cap_h", "operation": "join", "targets": [bname], "name": "CheckCover"}},
        ])

    append_steel_finish(cmds, bname, FINISH_PIPE)
    base_params = ["ftf", "od", "tf", "bore", "neck_od", "bulge_od", "collar_l", "pcd", "hd", "n_bolts"]
    all_params = base_params + extra_mm_params
    cmds.append({"command": "config.configure", "params": {"params": all_params}})
    rows = []
    seen = set()
    for rname, v in valid_rows:
        if rname in seen:
            continue
        seen.add(rname)
        rows.append(rname)
        rv = {
            "param:ftf": fmt_mm(v["ftf"]), "param:od": fmt_mm(v["od"]), "param:tf": fmt_mm(v["tf"]),
            "param:bore": fmt_mm(v["bore"]), "param:neck_od": fmt_mm(v["neck_od"]),
            "param:bulge_od": fmt_mm(v["bulge_od"]), "param:collar_l": fmt_mm(v["collar_l"]),
            "param:pcd": fmt_mm(v["pcd"]), "param:hd": fmt_mm(v["hd"]), "param:n_bolts": str(v["n_bolts"]),
        }
        for k in extra_mm_params:
            rv[f"param:{k}"] = fmt_mm(v[k])
        cmds.append({"command": "config.row", "params": {"name": rname, "values": rv}})
    cmds.append({"command": "config.activate", "params": {"row": d0_name}})
    return {"commands": cmds}, rows


def make_steel_script(stype: str, specs: list):
    d0 = specs[len(specs) // 2]
    bname = f"Steel_{stype}"
    if stype in ("hbeam", "ipe"):
        t1_k = "t1" if stype == "hbeam" else "tw"
        t2_k = "t2" if stype == "hbeam" else "tf"
        cmds = [
            {"command": "parameters.add", "params": {"name": "H", "expression": fmt_mm(d0["h"])}},
            {"command": "parameters.add", "params": {"name": "B", "expression": fmt_mm(d0["b"])}},
            {"command": "parameters.add", "params": {"name": "t1", "expression": fmt_mm(d0[t1_k])}},
            {"command": "parameters.add", "params": {"name": "t2", "expression": fmt_mm(d0[t2_k])}},
            {"command": "parameters.add", "params": {"name": "L", "expression": "1000 mm"}},
            {"command": "sketch.create", "params": {"plane": "XY", "name": "SecSk"}},
            {"command": "sketch.line", "params": {"points": [
                ["-B / 2", "-H / 2"], ["B / 2", "-H / 2"], ["B / 2", "-H / 2 + t2"],
                ["t1 / 2", "-H / 2 + t2"], ["t1 / 2", "H / 2 - t2"], ["B / 2", "H / 2 - t2"],
                ["B / 2", "H / 2"], ["-B / 2", "H / 2"], ["-B / 2", "H / 2 - t2"],
                ["-t1 / 2", "H / 2 - t2"], ["-t1 / 2", "-H / 2 + t2"], ["-B / 2", "-H / 2 + t2"],
                ["-B / 2", "-H / 2"],
            ]}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.extrude", "params": {"distance": "L", "operation": "new", "body_name": bname, "name": "Extrude"}},
        ]
        append_steel_finish(cmds, bname, FINISH_STEEL)
        cmds.append({"command": "config.configure", "params": {"params": ["H", "B", "t1", "t2"]}})
        rows = []
        for s in specs:
            rows.append(s["name"])
            cmds.append({"command": "config.row", "params": {"name": s["name"], "values": {
                "param:H": fmt_mm(s["h"]), "param:B": fmt_mm(s["b"]),
                "param:t1": fmt_mm(s[t1_k]), "param:t2": fmt_mm(s[t2_k]),
            }}})
        cmds.append({"command": "config.activate", "params": {"row": d0["name"]}})
        return {"commands": cmds}, rows

    if stype == "channel":
        cmds = [
            {"command": "parameters.add", "params": {"name": "H", "expression": fmt_mm(d0["h"])}},
            {"command": "parameters.add", "params": {"name": "B", "expression": fmt_mm(d0["b"])}},
            {"command": "parameters.add", "params": {"name": "t1", "expression": fmt_mm(d0["t1"])}},
            {"command": "parameters.add", "params": {"name": "t2", "expression": fmt_mm(d0["t2"])}},
            {"command": "parameters.add", "params": {"name": "L", "expression": "1000 mm"}},
            {"command": "sketch.create", "params": {"plane": "XY", "name": "SecSk"}},
            {"command": "sketch.line", "params": {"points": [
                ["0 mm", "-H / 2"], ["B", "-H / 2"], ["B", "-H / 2 + t2"],
                ["t1", "-H / 2 + t2"], ["t1", "H / 2 - t2"], ["B", "H / 2 - t2"],
                ["B", "H / 2"], ["0 mm", "H / 2"], ["0 mm", "-H / 2"],
            ]}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.extrude", "params": {"distance": "L", "operation": "new", "body_name": bname, "name": "Extrude"}},
        ]
        append_steel_finish(cmds, bname, FINISH_STEEL)
        cmds.append({"command": "config.configure", "params": {"params": ["H", "B", "t1", "t2"]}})
        rows = []
        for s in specs:
            rows.append(s["name"])
            cmds.append({"command": "config.row", "params": {"name": s["name"], "values": {
                "param:H": fmt_mm(s["h"]), "param:B": fmt_mm(s["b"]),
                "param:t1": fmt_mm(s["t1"]), "param:t2": fmt_mm(s["t2"]),
            }}})
        cmds.append({"command": "config.activate", "params": {"row": d0["name"]}})
        return {"commands": cmds}, rows

    if stype == "angle":
        cmds = [
            {"command": "parameters.add", "params": {"name": "A", "expression": fmt_mm(d0["a"])}},
            {"command": "parameters.add", "params": {"name": "t", "expression": fmt_mm(d0["t"])}},
            {"command": "parameters.add", "params": {"name": "L", "expression": "1000 mm"}},
            {"command": "sketch.create", "params": {"plane": "XY", "name": "SecSk"}},
            {"command": "sketch.line", "params": {"points": [
                ["0 mm", "0 mm"], ["A", "0 mm"], ["A", "t"],
                ["t", "t"], ["t", "A"], ["0 mm", "A"], ["0 mm", "0 mm"],
            ]}},
            {"command": "sketch.finish", "params": {}},
            {"command": "solid.extrude", "params": {"distance": "L", "operation": "new", "body_name": bname, "name": "Extrude"}},
        ]
        append_steel_finish(cmds, bname, FINISH_STEEL)
        cmds.append({"command": "config.configure", "params": {"params": ["A", "t"]}})
        rows = []
        for s in specs:
            rows.append(s["name"])
            cmds.append({"command": "config.row", "params": {"name": s["name"], "values": {
                "param:A": fmt_mm(s["a"]), "param:t": fmt_mm(s["t"]),
            }}})
        cmds.append({"command": "config.activate", "params": {"row": d0["name"]}})
        return {"commands": cmds}, rows

    # shs (Square Tube)
    cmds = [
        {"command": "parameters.add", "params": {"name": "B", "expression": fmt_mm(d0["b"])}},
        {"command": "parameters.add", "params": {"name": "t", "expression": fmt_mm(d0["t"])}},
        {"command": "parameters.add", "params": {"name": "L", "expression": "1000 mm"}},
        {"command": "sketch.create", "params": {"plane": "XY", "name": "OuterSk"}},
        {"command": "sketch.line", "params": {"points": [
            ["-B / 2", "-B / 2"], ["B / 2", "-B / 2"], ["B / 2", "B / 2"], ["-B / 2", "B / 2"], ["-B / 2", "-B / 2"]
        ]}},
        {"command": "sketch.finish", "params": {}},
        {"command": "solid.extrude", "params": {"distance": "L", "operation": "new", "body_name": bname, "name": "Outer"}},
        {"command": "sketch.create", "params": {"plane": "XY", "offset": -1.0, "name": "InnerSk"}},
        {"command": "sketch.line", "params": {"points": [
            ["-B / 2 + t", "-B / 2 + t"], ["B / 2 - t", "-B / 2 + t"], ["B / 2 - t", "B / 2 - t"], ["-B / 2 + t", "B / 2 - t"], ["-B / 2 + t", "-B / 2 + t"]
        ]}},
        {"command": "sketch.finish", "params": {}},
        {"command": "solid.extrude", "params": {"distance": "L + 2 mm", "operation": "cut", "targets": [bname], "name": "Inner"}},
    ]
    append_steel_finish(cmds, bname, FINISH_STEEL)
    cmds.append({"command": "config.configure", "params": {"params": ["B", "t"]}})
    rows = []
    for s in specs:
        rows.append(s["name"])
        cmds.append({"command": "config.row", "params": {"name": s["name"], "values": {
            "param:B": fmt_mm(s["b"]), "param:t": fmt_mm(s["t"]),
        }}})
    cmds.append({"command": "config.activate", "params": {"row": d0["name"]}})
    return {"commands": cmds}, rows


def run_job(cli_path, rel_out, script_obj, out_root: Path, dry_run: bool):
    target_sc = out_root / rel_out
    if dry_run:
        payload = json.dumps(script_obj, ensure_ascii=False)
        assert len(script_obj["commands"]) >= 5 and len(payload) > 50
        return (rel_out, True, "dry-run ok")

    target_sc.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False, encoding="utf-8") as tf:
        json.dump(script_obj, tf, ensure_ascii=False)
        tmp_json = tf.name
    try:
        proc = subprocess.run(
            [cli_path, "run", tmp_json, "--save", str(target_sc)],
            capture_output=True, text=True, timeout=180,
        )
        if proc.returncode == 0 and target_sc.is_file():
            bak_path = target_sc.with_suffix(target_sc.suffix + ".bak")
            if bak_path.exists():
                try:
                    bak_path.unlink()
                except OSError:
                    pass
            return (rel_out, True, f"{target_sc.stat().st_size} B")
        err = (proc.stderr or proc.stdout or "unknown error").strip().splitlines()
        return (rel_out, False, err[-1] if err else f"exit {proc.returncode}")
    except Exception as ex:
        return (rel_out, False, str(ex))
    finally:
        try:
            os.remove(tmp_json)
        except OSError:
            pass


def main():
    ap = argparse.ArgumentParser(description="Generate SolidCraft KS/ASME Piping .sc Family Table Library")
    ap.add_argument("--out", default="piping-lib", help="Output library directory (default: piping-lib)")
    ap.add_argument("--cli", default=None, help="Path to solidcraft-cli(.exe)")
    ap.add_argument("--workers", type=int, default=4, help="Parallel CLI workers (default: 4)")
    ap.add_argument("--zip", dest="zip_out", default=None, help="Optional path to package a clean distributable piping-lib ZIP")
    ap.add_argument("--dry-run", action="store_true", help="Validate all scripts without running solidcraft-cli")
    args = ap.parse_args()

    repo_root = Path(__file__).resolve().parent.parent
    specs_path = repo_root / "src" / "specs.rs"
    if not specs_path.is_file():
        print(f"[ERROR] Could not find {specs_path}", file=sys.stderr)
        return 1

    cli_path = None if args.dry_run else find_solidcraft_cli(args.cli)
    if not args.dry_run and not cli_path:
        print("[ERROR] solidcraft-cli not found.", file=sys.stderr)
        return 1

    sp = parse_all_specs(specs_path)
    out_root = (repo_root / args.out) if not os.path.isabs(args.out) else Path(args.out)

    jobs = []
    index_entries = {}

    # 1) Pipes (1 file)
    scr, rows = make_pipe_script(sp["pipes"])
    jobs.append(("pipes/pipe.sc", scr))
    index_entries["pipes/pipe.sc"] = rows

    # 2) Fittings (5 files)
    for fn, scr, rows in [
        ("fittings/elbow90_lr.sc", *make_elbow_script(sp["pipes"], sp["fittings"], 90, "lr")),
        ("fittings/elbow90_sr.sc", *make_elbow_script(sp["pipes"], sp["fittings"], 90, "sr")),
        ("fittings/elbow45_lr.sc", *make_elbow_script(sp["pipes"], sp["fittings"], 45, "lr")),
        ("fittings/tee.sc", *make_tee_script(sp["pipes"], sp["fittings"])),
        ("fittings/reducer_con.sc", *make_reducer_script()),
    ]:
        jobs.append((fn, scr))
        index_entries[fn] = rows

    # 3) Flanges (grouped by std, rating, type, facing)
    by_rating = {}
    for fl in sp["flanges"]:
        by_rating.setdefault((fl["std"], fl["rating"]), []).append(fl)
    for (std, rating), grp in sorted(by_rating.items()):
        for ftype in ("so", "wn", "bl"):
            if ftype == "so":
                sub = [g for g in grp if g.get("y_so") is not None and g.get("bore_so") is not None]
            elif ftype == "wn":
                sub = [g for g in grp if g.get("y_wn") is not None and g.get("bore_wn") is not None]
            else:
                sub = grp
            if not sub:
                continue
            for facing in ("rf", "ff"):
                fn = f"flanges/{std}_{rating.lower()}_{ftype}_{facing}.sc"
                scr, rows = make_flange_script(sub, std, rating, ftype, facing)
                jobs.append((fn, scr))
                index_entries[fn] = rows

    # 4) Valves (5 files)
    for vtype in ("gate", "ball", "globe", "check", "butterfly"):
        fn = f"valves/{vtype}.sc"
        scr, rows = make_valve_script(vtype, sp["valves"], sp["flanges"], sp["pipes"])
        jobs.append((fn, scr))
        index_entries[fn] = rows

    # 5) Structural Steel (5 files)
    for stype, key in [("hbeam", "hbeams"), ("channel", "channels"), ("angle", "angles"), ("ipe", "ipes"), ("shs", "sq_tubes")]:
        fn = f"steel/{stype}.sc"
        scr, rows = make_steel_script(stype, sp[key])
        jobs.append((fn, scr))
        index_entries[fn] = rows

    total_rows = sum(len(r) for r in index_entries.values())
    print("==============================================================")
    print(" KS/ASME Piping & Steel Family Table Generator v0.5.2")
    print(f" Files: {len(jobs)} .sc family tables | Configurations: {total_rows} rows")
    if not args.dry_run:
        print(f" CLI  : {cli_path}")
        print(f" Out  : {out_root}")
    print("==============================================================")

    t0 = time.time()
    ok_cnt = 0
    fail_list = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.workers)) as pool:
        futs = [pool.submit(run_job, cli_path, rel_out, scr, out_root, args.dry_run) for rel_out, scr in jobs]
        for idx, fut in enumerate(concurrent.futures.as_completed(futs), 1):
            rel_out, ok, info = fut.result()
            if ok:
                ok_cnt += 1
                if idx % 10 == 0 or idx == len(jobs):
                    print(f"  [{idx:2d}/{len(jobs)}] OK  {rel_out} ({info})")
            else:
                fail_list.append((rel_out, info))
                print(f"  [{idx:2d}/{len(jobs)}] ERR {rel_out}: {info}")

    if not args.dry_run:
        out_root.mkdir(parents=True, exist_ok=True)
        # Remove any stray .bak backup files left by solidcraft-cli --save
        for bak in out_root.rglob("*.bak"):
            try:
                bak.unlink()
            except OSError:
                pass
        (out_root / "library_index.json").write_text(
            json.dumps(
                {
                    "schema_version": 2,
                    "generator_version": "0.5.2",
                    "min_plugin_version": "0.5.0",
                    "valve_operators": True,
                    "files": index_entries,
                    "total_configurations": total_rows,
                },
                indent=2,
                ensure_ascii=False,
            ) + "\n",
            encoding="utf-8",
        )
        if args.zip_out and not fail_list:
            zp_path = Path(args.zip_out)
            if not zp_path.is_absolute():
                zp_path = repo_root / zp_path
            with zipfile.ZipFile(zp_path, "w", zipfile.ZIP_DEFLATED) as zf:
                for fpath in sorted(out_root.rglob("*")):
                    if fpath.is_file() and fpath.suffix != ".bak":
                        arc = Path("piping-lib") / fpath.relative_to(out_root)
                        zf.write(fpath, arc.as_posix())
            print(f"Packaged clean library ZIP: {zp_path} ({zp_path.stat().st_size:,} B)")

    print(f"\nDone in {time.time() - t0:.1f}s: {ok_cnt}/{len(jobs)} succeeded, {len(fail_list)} failed.")
    return 0 if not fail_list else 2


if __name__ == "__main__":
    sys.exit(main())
