"""Canonical names for the bodies of an Onshape STEP export, whatever build123d version reads it.

build123d up to 0.13 rewrote STEP product names ("U4 Screen face (top edge: ...)" -> "U4_Screen_face__top_edge_..."),
0.14 keeps them as written. Both map to the same canonical name: every character other than a letter, a digit,
'#' or '-' becomes '_' (so "W2 Cleat back bottom 1 (221.1 long)" -> "W2_Cleat_back_bottom_1__221_1_long_").
Match parts by canonical prefix ("U1_", "P5a_", "REF_Beelink").
"""

from __future__ import annotations

import re

from build123d import Shape

_NON_NAME_CHARS = re.compile(r"[^A-Za-z0-9#\-]")


def canonical(name: str) -> str:
    """The canonical form of a STEP product name, raw or as rewritten by build123d <= 0.13."""
    return _NON_NAME_CHARS.sub("_", name)


def step_label(shape: Shape) -> str:
    """Canonical name of a body read with build123d's import_step."""
    return canonical(shape.label)
