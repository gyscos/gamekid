FeatureScript 3132;
import(path : "onshape/std/geometry.fs", version : "3132.0");

/*
 * Build B screen unit: front I/O plate P3, in the tilted screen face U4 (feature `ioPlates`). The rear USB-C power
 * inlet P7 is modelled locally (p7_inlet.py).
 *
 * Modelled in its installed position in the unit frame (X right, Y backwards, Z up; see build-b-spec.md). The plate
 * is built in a local frame first, then placed:
 *   local x along the panel (+u = +X), local y up the panel (+v),
 *   local z out of the panel (outer surface at z = 0, the unit inside at z < 0; depth d = -z).
 *
 * Layout: a plug filling the panel opening (fit clearance per side, depth = board thickness, front flush with the
 * panel's outer surface) plus a rear flange bearing on the panel's inner face.
 *
 * Print orientation: flange back face down on the bed. Every section only shrinks upwards (plug on top of
 * the flange) and the visible front face is the top surface. The rear pockets open on the bed, so each web is a
 * roof with holes in it: every such hole gets a stepped bridge (the Voron counterbore trick) in the first two
 * layers above the pocket roof: a slot as wide as the hole running wall to wall across the pocket, then (round
 * holes) a square as wide as the hole at 90 deg to it, then the hole. Pocket roofs sit on layer boundaries
 * (`layerHeight`), the webs keep their full thickness outside the steps.
 */

const MIN_WALL_MM = 1.6;
const OVERSHOOT_MM = 1; // tool bodies run past the faces they cut through
const RIB_DIA_MM = 1.6;
/** mm behind the front face where the crush ribs start (the visible edge stays straight). */
const RIB_START_MM = 0.5;
/** Length of the cone that brings a rib from flush with the plug side to full height (0.5 proud: about 18 deg). */
const RIB_TAPER_MM = 1.5;
/** Smallest cone tip radius, for ribs almost as tall as their radius. */
const RIB_TIP_MIN_R_MM = 0.1;
/** mm from the jack axis that the jack nut covers (round slotted nut, 9.9 OD, measured) plus 1 of margin. */
const JACK_NUT_CLEAR_MM = 6.0;
/** mm: 45 deg lead-in where a screw enters a printed part, and at heat-set insert mouths. */
const SCREW_LEAD_IN_MM = 0.5;
/** mm: 45 deg chamfer on bed-face mouths that something is pushed into (elephant's foot would narrow them). */
const BED_MOUTH_CHAMFER_MM = 0.4;

// GENERATED MARKS BEGIN (p3_marks_fs.py)
/** Volume scale ring segment (mm, from the knob centre): off at 60.0 deg, 315.0 deg clockwise to max, width growing, half-round ends. */
const SCALE_RING_MM = [[8.41, 6.453], [8.762, 5.966], [9.086, 5.459], [9.381, 4.936], [9.646, 4.396], [9.879, 3.842], [10.081, 3.276], [10.251, 2.699], [10.387, 2.113], [10.49, 1.521], [10.56, 0.924], [10.595, 0.324], [10.596, -0.277], [10.564, -0.878], [10.497, -1.475], [10.396, -2.068], [10.262, -2.654], [10.095, -3.232], [9.896, -3.799], [9.665, -4.354], [9.402, -4.895], [9.11, -5.42], [8.788, -5.927], [8.438, -6.416], [8.06, -6.884], [7.657, -7.33], [7.229, -7.752], [6.778, -8.15], [6.305, -8.521], [5.812, -8.865], [5.3, -9.18], [4.771, -9.466], [4.227, -9.721], [3.669, -9.945], [3.099, -10.137], [2.519, -10.296], [1.932, -10.423], [1.338, -10.515], [0.739, -10.574], [0.139, -10.599], [-0.462, -10.59], [-1.062, -10.547], [-1.658, -10.469], [-2.249, -10.359], [-2.833, -10.214], [-3.407, -10.037], [-3.971, -9.828], [-4.522, -9.587], [-5.058, -9.315], [-5.578, -9.014], [-6.08, -8.683], [-6.562, -8.324], [-7.024, -7.939], [-7.463, -7.528], [-7.877, -7.093], [-8.267, -6.635], [-8.63, -6.155], [-8.965, -5.656], [-9.271, -5.139], [-9.547, -4.605], [-9.793, -4.056], [-10.007, -3.495], [-10.189, -2.922], [-10.339, -2.339], [-10.455, -1.75], [-10.537, -1.154], [-10.585, -0.555], [-10.6, 0.046], [-10.58, 0.647], [-10.527, 1.246], [-10.439, 1.841], [-10.318, 2.43], [-10.163, 3.011], [-9.976, 3.582], [-9.757, 4.142], [-9.507, 4.688], [-9.226, 5.22], [-8.915, 5.734], [-8.576, 6.231], [-8.209, 6.707], [-7.815, 7.161], [-7.397, 7.593], [-6.954, 8.0], [-6.49, 8.381], [-6.004, 8.736], [-5.499, 9.062], [-4.976, 9.359], [-4.438, 9.626], [-3.885, 9.862], [-3.32, 10.067], [-2.743, 10.239], [-2.521, 10.314], [-2.309, 10.419], [-2.114, 10.549], [-1.937, 10.705], [-1.781, 10.882], [-1.651, 11.077], [-1.546, 11.289], [-1.471, 11.512], [-1.425, 11.743], [-1.409, 11.977], [-1.425, 12.212], [-1.471, 12.443], [-1.546, 12.666], [-1.651, 12.877], [-1.781, 13.073], [-1.937, 13.25], [-2.114, 13.406], [-2.309, 13.536], [-2.521, 13.64], [-2.743, 13.716], [-2.974, 13.762], [-3.209, 13.777], [-3.444, 13.762], [-3.675, 13.716], [-4.438, 13.458], [-5.183, 13.158], [-5.909, 12.817], [-6.612, 12.436], [-7.292, 12.016], [-7.945, 11.56], [-8.57, 11.068], [-9.164, 10.542], [-9.727, 9.985], [-10.256, 9.398], [-10.75, 8.783], [-11.208, 8.143], [-11.627, 7.479], [-12.007, 6.793], [-12.347, 6.089], [-12.646, 5.368], [-12.902, 4.632], [-13.117, 3.885], [-13.288, 3.129], [-13.415, 2.365], [-13.499, 1.598], [-13.539, 0.828], [-13.535, 0.059], [-13.488, -0.707], [-13.398, -1.467], [-13.264, -2.22], [-13.089, -2.962], [-12.872, -3.691], [-12.615, -4.405], [-12.318, -5.102], [-11.983, -5.78], [-11.611, -6.436], [-11.203, -7.069], [-10.761, -7.676], [-10.286, -8.255], [-9.78, -8.806], [-9.244, -9.326], [-8.682, -9.813], [-8.094, -10.267], [-7.482, -10.685], [-6.849, -11.068], [-6.197, -11.413], [-5.527, -11.72], [-4.843, -11.987], [-4.147, -12.215], [-3.44, -12.403], [-2.725, -12.55], [-2.004, -12.656], [-1.281, -12.72], [-0.556, -12.743], [0.167, -12.726], [0.886, -12.667], [1.599, -12.568], [2.303, -12.428], [2.997, -12.25], [3.679, -12.032], [4.345, -11.777], [4.994, -11.486], [5.624, -11.158], [6.233, -10.796], [6.82, -10.402], [7.381, -9.975], [7.916, -9.518], [8.423, -9.033], [8.901, -8.521], [9.348, -7.984], [9.763, -7.424], [10.144, -6.842], [10.49, -6.241], [10.802, -5.623], [11.077, -4.99], [11.315, -4.343], [11.516, -3.686], [11.678, -3.02], [11.802, -2.348], [11.888, -1.671], [11.934, -0.992], [11.943, -0.313], [11.912, 0.364], [11.844, 1.036], [11.737, 1.702], [11.594, 2.359], [11.413, 3.005], [11.197, 3.638], [10.946, 4.257], [10.661, 4.858], [10.343, 5.441], [9.993, 6.004], [9.612, 6.545], [9.203, 7.062], [9.16, 7.111], [9.111, 7.154], [9.056, 7.19], [8.998, 7.219], [8.936, 7.24], [8.871, 7.253], [8.806, 7.257], [8.741, 7.253], [8.677, 7.24], [8.615, 7.219], [8.556, 7.19], [8.502, 7.154], [8.453, 7.111], [8.41, 7.062], [8.373, 7.007], [8.344, 6.949], [8.323, 6.887], [8.31, 6.823], [8.306, 6.757], [8.31, 6.692], [8.323, 6.628], [8.344, 6.566], [8.373, 6.507]];
/** Centre of the OFF label from the knob centre (mm). */
const SCALE_OFF_CENTRE_MM = [8.604, 12.287];
/** OFF label outlines (mm, from its centre): M+ Rounded 1c ExtraBold, 4.0 mm cap height. */
const SCALE_OFF_LOOPS_MM = [
        [[2.779, -1.947], [2.88, -1.947], [2.981, -1.947], [3.083, -1.947], [3.198, -1.924], [3.294, -1.856], [3.359, -1.758], [3.381, -1.643], [3.381, -1.518], [3.381, -1.394], [3.381, -1.27], [3.381, -1.146], [3.381, -1.021], [3.381, -0.897], [3.381, -0.773], [3.381, -0.649], [3.381, -0.524], [3.381, -0.4], [3.393, -0.364], [3.429, -0.352], [3.548, -0.352], [3.668, -0.352], [3.787, -0.352], [3.906, -0.352], [4.025, -0.352], [4.144, -0.352], [4.263, -0.352], [4.382, -0.352], [4.501, -0.352], [4.617, -0.33], [4.714, -0.264], [4.782, -0.168], [4.805, -0.053], [4.805, -0.011], [4.805, 0.032], [4.782, 0.147], [4.714, 0.243], [4.617, 0.308], [4.501, 0.331], [4.382, 0.331], [4.263, 0.331], [4.144, 0.331], [4.025, 0.331], [3.906, 0.331], [3.787, 0.331], [3.668, 0.331], [3.548, 0.331], [3.429, 0.331], [3.393, 0.343], [3.381, 0.379], [3.381, 0.492], [3.381, 0.606], [3.381, 0.719], [3.381, 0.833], [3.381, 0.946], [3.381, 1.06], [3.381, 1.173], [3.395, 1.206], [3.429, 1.216], [3.547, 1.216], [3.665, 1.216], [3.783, 1.216], [3.901, 1.216], [4.019, 1.216], [4.137, 1.216], [4.254, 1.216], [4.372, 1.216], [4.49, 1.216], [4.608, 1.216], [4.724, 1.239], [4.821, 1.307], [4.889, 1.404], [4.912, 1.52], [4.912, 1.581], [4.912, 1.643], [4.889, 1.759], [4.821, 1.856], [4.724, 1.923], [4.608, 1.947], [4.486, 1.947], [4.364, 1.947], [4.242, 1.947], [4.12, 1.947], [3.998, 1.947], [3.876, 1.947], [3.754, 1.947], [3.632, 1.947], [3.51, 1.947], [3.388, 1.947], [3.266, 1.947], [3.145, 1.947], [3.023, 1.947], [2.901, 1.947], [2.779, 1.947], [2.663, 1.923], [2.565, 1.856], [2.498, 1.759], [2.475, 1.643], [2.475, 1.521], [2.475, 1.399], [2.475, 1.278], [2.475, 1.156], [2.475, 1.034], [2.475, 0.913], [2.475, 0.791], [2.475, 0.669], [2.475, 0.548], [2.475, 0.426], [2.475, 0.304], [2.475, 0.183], [2.475, 0.061], [2.475, -0.061], [2.475, -0.183], [2.475, -0.304], [2.475, -0.426], [2.475, -0.548], [2.475, -0.669], [2.475, -0.791], [2.475, -0.913], [2.475, -1.034], [2.475, -1.156], [2.475, -1.278], [2.475, -1.399], [2.475, -1.521], [2.475, -1.643], [2.498, -1.759], [2.565, -1.856], [2.663, -1.923]],
        [[-1.755, -1.469], [-1.676, -1.378], [-1.605, -1.281], [-1.541, -1.18], [-1.484, -1.074], [-1.434, -0.964], [-1.392, -0.852], [-1.356, -0.737], [-1.327, -0.62], [-1.304, -0.503], [-1.287, -0.384], [-1.274, -0.264], [-1.267, -0.144], [-1.264, -0.024], [-1.265, 0.096], [-1.271, 0.217], [-1.281, 0.336], [-1.296, 0.456], [-1.317, 0.574], [-1.344, 0.691], [-1.377, 0.807], [-1.417, 0.92], [-1.463, 1.031], [-1.517, 1.138], [-1.579, 1.242], [-1.647, 1.341], [-1.723, 1.434], [-1.805, 1.522], [-1.894, 1.603], [-1.988, 1.677], [-2.088, 1.744], [-2.193, 1.803], [-2.302, 1.854], [-2.414, 1.897], [-2.529, 1.932], [-2.646, 1.959], [-2.765, 1.979], [-2.884, 1.992], [-3.004, 1.999], [-3.124, 2.0], [-3.244, 1.995], [-3.364, 1.985], [-3.483, 1.968], [-3.601, 1.943], [-3.717, 1.912], [-3.83, 1.872], [-3.941, 1.824], [-4.047, 1.769], [-4.149, 1.705], [-4.246, 1.633], [-4.337, 1.555], [-4.421, 1.469], [-4.5, 1.378], [-4.571, 1.281], [-4.635, 1.18], [-4.692, 1.074], [-4.742, 0.964], [-4.784, 0.852], [-4.82, 0.737], [-4.849, 0.62], [-4.872, 0.503], [-4.889, 0.384], [-4.902, 0.264], [-4.909, 0.144], [-4.912, 0.024], [-4.911, -0.096], [-4.905, -0.217], [-4.895, -0.336], [-4.88, -0.456], [-4.859, -0.574], [-4.832, -0.691], [-4.799, -0.807], [-4.759, -0.92], [-4.713, -1.031], [-4.659, -1.138], [-4.597, -1.242], [-4.529, -1.341], [-4.453, -1.434], [-4.371, -1.522], [-4.282, -1.603], [-4.188, -1.677], [-4.088, -1.744], [-3.983, -1.803], [-3.875, -1.854], [-3.762, -1.897], [-3.647, -1.932], [-3.53, -1.959], [-3.411, -1.979], [-3.292, -1.992], [-3.172, -1.999], [-3.052, -2.0], [-2.932, -1.995], [-2.812, -1.985], [-2.693, -1.968], [-2.575, -1.943], [-2.459, -1.912], [-2.346, -1.872], [-2.235, -1.824], [-2.129, -1.769], [-2.027, -1.705], [-1.93, -1.633], [-1.839, -1.555]],
        [[-2.192, 0.0], [-2.194, -0.121], [-2.201, -0.242], [-2.214, -0.362], [-2.233, -0.481], [-2.261, -0.599], [-2.298, -0.714], [-2.347, -0.825], [-2.408, -0.929], [-2.484, -1.023], [-2.575, -1.103], [-2.678, -1.166], [-2.79, -1.211], [-2.907, -1.239], [-3.028, -1.252], [-3.148, -1.252], [-3.269, -1.239], [-3.386, -1.211], [-3.498, -1.166], [-3.601, -1.103], [-3.692, -1.023], [-3.768, -0.929], [-3.829, -0.825], [-3.878, -0.714], [-3.915, -0.599], [-3.943, -0.481], [-3.962, -0.362], [-3.975, -0.242], [-3.982, -0.121], [-3.984, 0.0], [-3.982, 0.121], [-3.975, 0.242], [-3.962, 0.362], [-3.943, 0.481], [-3.915, 0.599], [-3.878, 0.714], [-3.829, 0.825], [-3.768, 0.929], [-3.692, 1.023], [-3.601, 1.103], [-3.498, 1.166], [-3.386, 1.211], [-3.269, 1.239], [-3.148, 1.252], [-3.028, 1.252], [-2.907, 1.239], [-2.79, 1.211], [-2.678, 1.166], [-2.575, 1.103], [-2.484, 1.023], [-2.408, 0.929], [-2.347, 0.825], [-2.298, 0.714], [-2.261, 0.599], [-2.233, 0.481], [-2.214, 0.362], [-2.201, 0.242], [-2.194, 0.121]],
        [[-0.389, -1.947], [-0.288, -1.947], [-0.187, -1.947], [-0.085, -1.947], [0.03, -1.924], [0.126, -1.856], [0.191, -1.758], [0.213, -1.643], [0.213, -1.518], [0.213, -1.394], [0.213, -1.27], [0.213, -1.146], [0.213, -1.021], [0.213, -0.897], [0.213, -0.773], [0.213, -0.649], [0.213, -0.524], [0.213, -0.4], [0.225, -0.364], [0.261, -0.352], [0.38, -0.352], [0.5, -0.352], [0.619, -0.352], [0.738, -0.352], [0.857, -0.352], [0.976, -0.352], [1.095, -0.352], [1.214, -0.352], [1.333, -0.352], [1.449, -0.33], [1.546, -0.264], [1.614, -0.168], [1.637, -0.053], [1.637, -0.011], [1.637, 0.032], [1.614, 0.147], [1.546, 0.243], [1.449, 0.308], [1.333, 0.331], [1.214, 0.331], [1.095, 0.331], [0.976, 0.331], [0.857, 0.331], [0.738, 0.331], [0.619, 0.331], [0.5, 0.331], [0.38, 0.331], [0.261, 0.331], [0.225, 0.343], [0.213, 0.379], [0.213, 0.492], [0.213, 0.606], [0.213, 0.719], [0.213, 0.833], [0.213, 0.946], [0.213, 1.06], [0.213, 1.173], [0.227, 1.206], [0.261, 1.216], [0.379, 1.216], [0.497, 1.216], [0.615, 1.216], [0.733, 1.216], [0.851, 1.216], [0.969, 1.216], [1.086, 1.216], [1.204, 1.216], [1.322, 1.216], [1.44, 1.216], [1.556, 1.239], [1.653, 1.307], [1.721, 1.404], [1.744, 1.52], [1.744, 1.581], [1.744, 1.643], [1.721, 1.759], [1.653, 1.856], [1.556, 1.923], [1.44, 1.947], [1.318, 1.947], [1.196, 1.947], [1.074, 1.947], [0.952, 1.947], [0.83, 1.947], [0.708, 1.947], [0.586, 1.947], [0.464, 1.947], [0.342, 1.947], [0.22, 1.947], [0.098, 1.947], [-0.023, 1.947], [-0.145, 1.947], [-0.267, 1.947], [-0.389, 1.947], [-0.505, 1.923], [-0.603, 1.856], [-0.67, 1.759], [-0.693, 1.643], [-0.693, 1.521], [-0.693, 1.399], [-0.693, 1.278], [-0.693, 1.156], [-0.693, 1.034], [-0.693, 0.913], [-0.693, 0.791], [-0.693, 0.669], [-0.693, 0.548], [-0.693, 0.426], [-0.693, 0.304], [-0.693, 0.183], [-0.693, 0.061], [-0.693, -0.061], [-0.693, -0.183], [-0.693, -0.304], [-0.693, -0.426], [-0.693, -0.548], [-0.693, -0.669], [-0.693, -0.791], [-0.693, -0.913], [-0.693, -1.034], [-0.693, -1.156], [-0.693, -1.278], [-0.693, -1.399], [-0.693, -1.521], [-0.693, -1.643], [-0.67, -1.759], [-0.603, -1.856], [-0.505, -1.923]]
    ];
/** Headphone icon outline (mm, from its bounding-box centre), stroke 1.0 mm. */
const HEADPHONE_ICON_MM = [[-3.945, -3.861], [-4.082, -3.848], [-4.213, -3.808], [-4.334, -3.743], [-4.44, -3.656], [-4.527, -3.55], [-4.592, -3.429], [-4.632, -3.298], [-4.645, -3.161], [-4.645, -1.161], [-4.632, -1.025], [-4.592, -0.893], [-4.527, -0.772], [-4.44, -0.666], [-4.334, -0.579], [-4.213, -0.514], [-4.092, -0.478], [-4.089, 0.059], [-4.012, 0.608], [-3.856, 1.158], [-3.681, 1.569], [-3.482, 1.929], [-3.236, 2.281], [-3.041, 2.514], [-2.75, 2.805], [-2.517, 3.0], [-2.165, 3.246], [-1.789, 3.453], [-1.41, 3.614], [-1.0, 3.74], [-0.579, 3.823], [-0.152, 3.861], [0.152, 3.861], [0.579, 3.823], [0.983, 3.744], [1.394, 3.62], [1.789, 3.453], [2.058, 3.31], [2.417, 3.076], [2.737, 2.817], [3.041, 2.514], [3.312, 2.181], [3.546, 1.822], [3.689, 1.553], [3.856, 1.158], [3.976, 0.764], [4.059, 0.343], [4.097, -0.084], [4.092, -0.478], [4.213, -0.514], [4.334, -0.579], [4.44, -0.666], [4.527, -0.772], [4.592, -0.893], [4.632, -1.025], [4.645, -1.161], [4.645, -3.161], [4.632, -3.298], [4.592, -3.429], [4.527, -3.55], [4.44, -3.656], [4.334, -3.743], [4.213, -3.808], [4.082, -3.848], [3.945, -3.861], [3.145, -3.861], [3.009, -3.848], [2.877, -3.808], [2.756, -3.743], [2.65, -3.656], [2.563, -3.55], [2.499, -3.429], [2.459, -3.298], [2.445, -3.161], [2.445, -1.161], [2.459, -1.025], [2.499, -0.893], [2.563, -0.772], [2.65, -0.666], [2.756, -0.579], [2.877, -0.514], [3.009, -0.475], [3.091, -0.466], [3.092, -0.452], [3.098, -0.128], [3.07, 0.195], [3.008, 0.514], [2.874, 0.925], [2.685, 1.314], [2.508, 1.586], [2.375, 1.757], [2.074, 2.068], [1.822, 2.272], [1.643, 2.393], [1.261, 2.596], [0.854, 2.744], [0.431, 2.834], [0.108, 2.862], [-0.108, 2.862], [-0.538, 2.817], [-0.958, 2.712], [-1.261, 2.596], [-1.643, 2.393], [-1.909, 2.207], [-2.23, 1.917], [-2.508, 1.586], [-2.685, 1.314], [-2.874, 0.925], [-3.008, 0.514], [-3.083, 0.088], [-3.098, -0.344], [-3.091, -0.466], [-3.009, -0.475], [-2.877, -0.514], [-2.756, -0.579], [-2.65, -0.666], [-2.563, -0.772], [-2.499, -0.893], [-2.459, -1.025], [-2.445, -1.161], [-2.445, -3.161], [-2.459, -3.298], [-2.499, -3.429], [-2.563, -3.55], [-2.65, -3.656], [-2.756, -3.743], [-2.877, -3.808], [-3.009, -3.848], [-3.145, -3.861]];
/** Headphone icon bounding box (mm): width, height. */
const HEADPHONE_ICON_SIZE_MM = [9.291, 7.722];
/** Icon centre v from the knob centre (mm; placed at the jack u): its top lines up with the OFF label top. */
const HEADPHONE_ICON_V_MM = 10.426;
// GENERATED MARKS END

function v3(x is number, y is number, z is number) returns Vector
{
    return vector(x, y, z) * millimeter;
}

function toMm(value is ValueWithUnits) returns number
{
    return value / millimeter;
}

/** Axis-aligned box in the local frame, from depth d0 to depth d1 (d = -z). */
function localBox(context is Context, id is Id, xc is number, yc is number, w is number, h is number,
    d0 is number, d1 is number)
{
    fCuboid(context, id, { "corner1" : v3(xc - w / 2, yc - h / 2, -d0), "corner2" : v3(xc + w / 2, yc + h / 2, -d1) });
}

/** Cylinder along the local z axis, from depth d0 to depth d1 (d = -z). */
function localRod(context is Context, id is Id, xc is number, yc is number, dia is number, d0 is number, d1 is number)
{
    fCylinder(context, id, { "bottomCenter" : v3(xc, yc, -d0), "topCenter" : v3(xc, yc, -d1), "radius" : dia / 2 * millimeter });
}

/**
 * Plate outline in the local (x, y) plane, centred on the origin: w x h, its -x end a half circle of radius h / 2
 * (centred on the knob, at kx), its +x corners rounded to cornerR.
 */
function knobEndOutline(w is number, h is number, cornerR is number) returns map
{
    if (cornerR <= 0 || cornerR > h / 2 || w < h / 2 + cornerR)
        throw regenError("P3 outline: corner radius or length out of range");
    return { "w" : w, "h" : h, "r" : cornerR, "kx" : -w / 2 + h / 2 };
}

/** The outline grown by `grow` all round (the half circle keeps its centre). */
function grownOutline(o is map, grow is number) returns map
{
    return { "w" : o.w + 2 * grow, "h" : o.h + 2 * grow, "r" : o.r + grow, "kx" : o.kx };
}

/** Prism of outline `o` from depth d0 to d1: half-circle cylinder, straight box, right corner cylinders. */
function outlinePrism(context is Context, id is Id, o is map, d0 is number, d1 is number)
{
    const x1 = o.kx + o.w - o.h / 2; // right edge (the outline may be grown around the same knob centre)
    localRod(context, id + "end", o.kx, 0, o.h, d0, d1);
    fCuboid(context, id + "mid", { "corner1" : v3(o.kx, -o.h / 2, -d0), "corner2" : v3(x1 - o.r, o.h / 2, -d1) });
    fCuboid(context, id + "right", { "corner1" : v3(x1 - o.r - 0.01, -o.h / 2 + o.r, -d0), "corner2" : v3(x1, o.h / 2 - o.r, -d1) });
    localRod(context, id + "cornerTop", x1 - o.r, o.h / 2 - o.r, 2 * o.r, d0, d1);
    localRod(context, id + "cornerBottom", x1 - o.r, -o.h / 2 + o.r, 2 * o.r, d0, d1);
}

/**
 * Smallest wall (mm) between the rectangle (centre xc, yc, size w x h) and the edge of the plug outline `o`:
 * straight edges, the half circle (corners left of its centre) and the right edge (its rounded corners ignored).
 */
function wallToOutline(o is map, xc is number, yc is number, w is number, h is number) returns number
{
    const x1 = o.kx + o.w - o.h / 2;
    var wall = min(o.h / 2 - (abs(yc) + h / 2), x1 - (xc + w / 2));
    for (var cx in [xc - w / 2, xc + w / 2])
    {
        if (cx >= o.kx)
            continue;
        for (var cy in [yc - h / 2, yc + h / 2])
            wall = min(wall, o.h / 2 - sqrt((cx - o.kx) ^ 2 + cy ^ 2));
    }
    return wall;
}

/** Warns when a rectangle (centre xc, yc, size w x h) leaves less than MIN_WALL_MM to the plug edge. */
function checkInsidePlug(context is Context, id is Id, what is string, plug is map,
    xc is number, yc is number, w is number, h is number)
{
    if (wallToOutline(plug, xc, yc, w, h) < MIN_WALL_MM)
        reportFeatureWarning(context, id, what ~ " is closer than " ~ MIN_WALL_MM ~ " mm to the plug edge");
}

/** Plug (front flush, depth t) + rear flange (outline grown by `flange`), unioned under id + "body". */
function plugAndFlange(context is Context, id is Id, plug is map, t is number, flangeT is number, flange is number,
    ribs is array, ribDia is number, ribHeight is number) returns Query
{
    outlinePrism(context, id + "body" + "plug", plug, 0, t);
    outlinePrism(context, id + "body" + "flange", grownOutline(plug, flange), t, t + flangeT);
    for (var i = 0; i < size(ribs); i += 1)
    {
        // Cone lead-in from flush with the plug side to full height, then the full rib.
        const d1 = RIB_START_MM + RIB_TAPER_MM;
        fCone(context, id + "body" + ("ribTip" ~ i), {
                    "topCenter" : v3(ribs[i][0], ribs[i][1], -RIB_START_MM),
                    "bottomCenter" : v3(ribs[i][0], ribs[i][1], -d1),
                    "topRadius" : max(ribDia / 2 - ribHeight, RIB_TIP_MIN_R_MM) * millimeter,
                    "bottomRadius" : ribDia / 2 * millimeter
                });
        localRod(context, id + "body" + ("rib" ~ i), ribs[i][0], ribs[i][1], ribDia, d1, t + 0.01);
    }
    const bodyQ = qCreatedBy(id + "body", EntityType.BODY);
    opBoolean(context, id + "body" + "union", { "tools" : bodyQ, "operationType" : BooleanOperationType.UNION });
    return bodyQ;
}

/**
 * Crush rib axis positions on the plug sides: 2 on each long straight side, 1 on the right side, 1 at the far end
 * of the half circle. Each rib is a cylinder of diameter ribDia whose crest stands ribHeight proud of the side.
 */
function ribPositions(plug is map, ribHeight is number, ribDia is number) returns array
{
    const inset = ribDia / 2 - ribHeight;
    const x1 = plug.kx + plug.w - plug.h / 2;
    const yr = plug.h / 2 - inset;
    const straight = x1 - plug.r - plug.kx;
    const xa = plug.kx + straight / 3;
    const xb = plug.kx + 2 * straight / 3;
    return [[xa, yr], [xb, yr], [xa, -yr], [xb, -yr], [x1 - inset, 0], [plug.kx - plug.h / 2 + inset, 0]];
}

/**
 * Chamfers the mouths of rectangular rear pockets (footprints) on the plate's back face (local z = -backFace), which
 * is the bed face in print: the pot, jack and USB socket go in from there. Edges are found by their midpoints.
 */
function chamferPocketMouths(context is Context, id is Id, body is Query, pockets is array, backFace is number)
{
    var edges = [];
    for (var k in pockets)
    {
        for (var pt in [[k.xc - k.w / 2, k.yc], [k.xc + k.w / 2, k.yc], [k.xc, k.yc - k.h / 2], [k.xc, k.yc + k.h / 2]])
            edges = append(edges, qContainsPoint(qOwnedByBody(body, EntityType.EDGE), v3(pt[0], pt[1], -backFace)));
    }
    opChamfer(context, id, {
                "entities" : qUnion(edges),
                "chamferType" : ChamferType.EQUAL_OFFSETS,
                "width" : BED_MOUTH_CHAMFER_MM * millimeter
            });
}

/** Pot pocket quarter turns (counter-clockwise) for each board direction; the offsets are given for DOWN. */
function boardTurns(run is BoardRun) returns number
{
    if (run == BoardRun.DOWN)
        return 0;
    if (run == BoardRun.RIGHT)
        return 1;
    if (run == BoardRun.UP)
        return 2;
    return 3;
}

/** (x, y) turned by `turns` quarter turns counter-clockwise. */
function quarterTurn(x is number, y is number, turns is number) returns array
{
    var p = [x, y];
    for (var i = 0; i < turns; i += 1)
        p = [-p[1], p[0]];
    return p;
}

/**
 * Recessed front marks, cut `depth` deep (the recess floors show the body's colour under the face colour): the volume
 * scale and OFF label around the knob at (kx, ky), and the headphone icon at (jx, ky + HEADPHONE_ICON_V_MM), from the
 * generated constants.
 */
function cutFrontMarks(context is Context, id is Id, kx is number, ky is number, jx is number, depth is number)
{
    // Sketched just in front of the face and cut back through it.
    var sketch = newSketchOnPlane(context, id + "sketch", { "sketchPlane" : plane(v3(0, 0, OVERSHOOT_MM), vector(0, 0, 1), vector(1, 0, 0)) });
    var loops = [SCALE_RING_MM];
    for (var loop in SCALE_OFF_LOOPS_MM)
    {
        var moved = [];
        for (var pt in loop)
            moved = append(moved, [pt[0] + SCALE_OFF_CENTRE_MM[0], pt[1] + SCALE_OFF_CENTRE_MM[1]]);
        loops = append(loops, moved);
    }
    var icon = [];
    for (var pt in HEADPHONE_ICON_MM)
        icon = append(icon, [pt[0] + jx - kx, pt[1] + HEADPHONE_ICON_V_MM]);
    loops = append(loops, icon);
    for (var i = 0; i < size(loops); i += 1)
    {
        var pts = [];
        for (var pt in loops[i])
            pts = append(pts, vector(kx + pt[0], ky + pt[1]) * millimeter);
        skPolyline(sketch, "loop" ~ i, { "points" : append(pts, pts[0]) });
    }
    skSolve(sketch);
    opExtrude(context, id + "extrude", {
                "entities" : qSketchRegion(id + "sketch", true),
                "direction" : vector(0, 0, -1),
                "endBound" : BoundingType.BLIND,
                "endDepth" : (OVERSHOOT_MM + depth) * millimeter
            });
    opDeleteBodies(context, id + "deleteSketch", { "entities" : qCreatedBy(id + "sketch", EntityType.BODY) });
}

/** Axis-aligned rectangle in the plate's local (x, y) plane: centre and size, mm. */
function footprint(xc is number, yc is number, w is number, h is number) returns map
{
    return { "xc" : xc, "yc" : yc, "w" : w, "h" : h };
}

/** A hole through a pocket roof: footprint (xc, yc, w, h) plus whether it is round (diameter w = h). */
function roofHole(xc is number, yc is number, w is number, h is number, isRound is boolean) returns map
{
    return { "xc" : xc, "yc" : yc, "w" : w, "h" : h, "isRound" : isRound };
}

/**
 * Stepped bridge cutters (under id) for `holes` through the roof of `pocket` (a footprint), whose roof is at depth
 * roofD (the pocket runs from roofD to the back; print up = towards the front, smaller depth). Layer 1 above the
 * roof (depth roofD - layer .. roofD): per hole, a slot as wide as the hole running wall to wall across the pocket
 * along y if `isSlotAlongY`, else along x. Layer 2: per round hole, a square as wide as the hole (a rectangular hole
 * already is its own layer-2 shape). The holes themselves are cut by the caller.
 */
function cutSteppedBridges(context is Context, id is Id, holes is array, pocket is map, roofD is number, layer is number,
    isSlotAlongY is boolean)
{
    for (var i = 0; i < size(holes); i += 1)
    {
        const hole = holes[i];
        const reaches = isSlotAlongY ? pocket.h > hole.h + 1e-6 : pocket.w > hole.w + 1e-6;
        if (reaches)
        {
            if (isSlotAlongY)
                localBox(context, id + ("slot" ~ i), hole.xc, pocket.yc, hole.w, pocket.h, roofD - layer, roofD + 0.01);
            else
                localBox(context, id + ("slot" ~ i), pocket.xc, hole.yc, pocket.w, hole.h, roofD - layer, roofD + 0.01);
        }
        if (hole.isRound)
            localBox(context, id + ("square" ~ i), hole.xc, hole.yc, hole.w, hole.h, roofD - 2 * layer, roofD - layer + 0.01);
    }
}

/** Warns when a pocket roof (at depth roofD of a plate fullT thick) is not on a print layer boundary. */
function checkRoofLayer(context is Context, id is Id, what is string, fullT is number, roofD is number, layer is number)
{
    const layers = (fullT - roofD) / layer;
    if (abs(layers - round(layers)) > 1e-6)
        reportFeatureWarning(context, id, what ~ " roof is " ~ (fullT - roofD) ~ " mm above the bed: not a multiple of the layer height");
}

/** Whether a stepped-bridge slot should run along y: across the pocket's shorter side (shorter layer-1 bridges). */
function isShortSideY(pocket is map) returns boolean
{
    return pocket.h <= pocket.w;
}

/** Warns when two rectangles (rear footprints of parts behind the plate) are closer than MIN_WALL_MM. */
function checkApart(context is Context, id is Id, what is string, a is map, b is map)
{
    const gapX = abs(a.xc - b.xc) - (a.w + b.w) / 2;
    const gapY = abs(a.yc - b.yc) - (a.h + b.h) / 2;
    if (gapX < MIN_WALL_MM && gapY < MIN_WALL_MM)
        reportFeatureWarning(context, id, what ~ " are closer than " ~ MIN_WALL_MM ~ " mm");
}

/**
 * Snap-in USB socket: rectangular cutout through a thin web (the clips catch behind it), a rear pocket giving the
 * clips room to spread, and an optional front recess for the bezel. Returns the rear footprint (pocket).
 */
function cutSnapInUsb(context is Context, id is Id, definition is map, plug is map,
    fullT is number, backD is number, pc is number) returns map
{
    const x = toMm(definition.snapX);
    const y = toMm(definition.snapY);
    const cutW = toMm(definition.snapCutW);
    const cutH = toMm(definition.snapCutH);
    const recess = toMm(definition.bezelRecessDepth);
    const webBack = recess + toMm(definition.snapWebT);
    if (webBack >= fullT)
        throw regenError("P3 snap-in web + bezel recess must be thinner than board + flange");
    const pocket = footprint(x, y, cutW + 2 * toMm(definition.snapClipRoomU), cutH + 2 * toMm(definition.snapClipRoomV));
    checkInsidePlug(context, id, "USB clip pocket", plug, pocket.xc, pocket.yc, pocket.w, pocket.h);
    localBox(context, id + "usbCut", x, y, cutW, cutH, -OVERSHOOT_MM, backD);
    localBox(context, id + "usbPocket", pocket.xc, pocket.yc, pocket.w, pocket.h, webBack, backD);
    const layer = toMm(definition.layerHeight);
    checkRoofLayer(context, id, "USB clip pocket", fullT, webBack, layer);
    cutSteppedBridges(context, id + "usbSteps", [roofHole(x, y, cutW, cutH, false)], pocket, webBack, layer, isShortSideY(pocket));
    if (recess > 0)
    {
        const bw = toMm(definition.bezelW) + 2 * pc;
        const bh = toMm(definition.bezelH) + 2 * pc;
        checkInsidePlug(context, id, "USB bezel recess", plug, x, y, bw, bh);
        localBox(context, id + "usbBezel", x, y, bw, bh, -OVERSHOOT_MM, recess);
    }
    return pocket;
}

/**
 * Screw-ear USB socket mounted from behind. FRONT_CSK: the snout passes through a web as thick as the snout is
 * long (socket mouth flush with the front), the ear flange sits in a rear recess against the web, and M3
 * countersunk screws from the front go into the threaded ears. REAR_INSERTS: the ear flange sits on the plate's
 * back face with M3 heat-set inserts from the back, and a tunnel wide enough for plug bodies leads to the
 * recessed socket mouth. Returns the rear footprint (ear flange).
 */
function cutScrewEarUsb(context is Context, id is Id, definition is map, plug is map,
    fullT is number, backD is number, pc is number) returns map
{
    const x = toMm(definition.earX);
    const y = toMm(definition.earY);
    const pitch = toMm(definition.earPitch);
    const snoutW = toMm(definition.snoutW) + 2 * pc;
    const snoutH = toMm(definition.snoutH) + 2 * pc;
    const flange = footprint(x, y, toMm(definition.earFlangeW) + 2 * pc, toMm(definition.earFlangeH) + 2 * pc);
    checkInsidePlug(context, id, "USB ear flange", plug, flange.xc, flange.yc, flange.w, flange.h);
    if (definition.earFixing == EarFixing.FRONT_CSK)
    {
        const webT = toMm(definition.snoutLength);
        if (webT >= fullT)
            throw regenError("P3 USB snout web must be thinner than board + flange");
        const hole = toMm(definition.cskHole);
        const head = toMm(definition.cskHeadDia);
        const headDepth = (head - hole) / 2; // 90 deg countersink
        if (headDepth >= webT)
            throw regenError("P3 USB countersink is deeper than the snout web");
        localBox(context, id + "usbSnout", x, y, snoutW, snoutH, -OVERSHOOT_MM, backD);
        localBox(context, id + "usbFlange", flange.xc, flange.yc, flange.w, flange.h, webT, backD);
        const layer = toMm(definition.layerHeight);
        checkRoofLayer(context, id, "USB ear flange pocket", fullT, webT, layer);
        cutSteppedBridges(context, id + "usbSteps", [roofHole(x, y, snoutW, snoutH, false),
                    roofHole(x - pitch / 2, y, hole, hole, true), roofHole(x + pitch / 2, y, hole, hole, true)],
            flange, webT, layer, isShortSideY(flange));
        for (var side in [-1, 1])
        {
            const hx = x + side * pitch / 2;
            localRod(context, id + ("usbHole" ~ (side + 1)), hx, y, hole, -OVERSHOOT_MM, webT + OVERSHOOT_MM);
            fCone(context, id + ("usbCsk" ~ (side + 1)), {
                        "bottomCenter" : v3(hx, y, 0.1), "bottomRadius" : (head / 2 + 0.1) * millimeter,
                        "topCenter" : v3(hx, y, -headDepth), "topRadius" : hole / 2 * millimeter });
        }
        return flange;
    }
    const insDia = toMm(definition.insertDia);
    const insDepth = toMm(definition.insertDepth);
    if (insDepth + 1 > fullT)
        throw regenError("P3 USB insert holes need 1 mm of plate in front of them");
    const tunnelW = max(toMm(definition.tunnelW), snoutW);
    const tunnelH = max(toMm(definition.tunnelH), snoutH);
    checkInsidePlug(context, id, "USB tunnel", plug, x, y, tunnelW, tunnelH);
    localBox(context, id + "usbTunnel", x, y, tunnelW, tunnelH, -OVERSHOOT_MM, backD);
    localRod(context, id + "usbInsL", x - pitch / 2, y, insDia, fullT - insDepth, backD);
    localRod(context, id + "usbInsR", x + pitch / 2, y, insDia, fullT - insDepth, backD);
    return flange;
}

function buildFrontPlate(context is Context, id is Id, definition is map, stage is box)
{
    stage[] = "P3 dimensions";
    const t = toMm(definition.boardT);
    const c = toMm(definition.openingFit);
    const pc = toMm(definition.partFit);
    const flangeT = toMm(definition.flangeT);
    const opening = knobEndOutline(toMm(definition.p6OpeningW), toMm(definition.p6OpeningH), toMm(definition.p6CornerR));
    const plug = grownOutline(opening, -c);
    const fullT = t + flangeT;
    const backD = fullT + OVERSHOOT_MM;
    const layer = toMm(definition.layerHeight);

    stage[] = "P3 body";
    const ribH = toMm(definition.ribHeight);
    const ribs = ribH > 0 ? ribPositions(plug, ribH, RIB_DIA_MM) : [];
    const bodyQ = plugAndFlange(context, id + "p6", plug, t, flangeT, toMm(definition.p6Flange) + c, ribs, RIB_DIA_MM, ribH);

    stage[] = "P3 USB";
    const usbRear = definition.usbStyle == UsbStyle.SNAP_IN
        ? cutSnapInUsb(context, id + "p6Cut", definition, plug, fullT, backD, pc)
        : cutScrewEarUsb(context, id + "p6Cut", definition, plug, fullT, backD, pc);

    stage[] = "P3 jack";
    const jx = toMm(definition.jackX);
    const jy = toMm(definition.jackY);
    const jpw = toMm(definition.jackPocketW);
    const jph = toMm(definition.jackPocketH);
    const jackWebT = toMm(definition.jackWebT);
    if (jackWebT >= fullT)
        throw regenError("P3 jack web must be thinner than board + flange");
    checkInsidePlug(context, id, "Jack pocket", plug, jx, jy, jpw, jph);
    const jackHole = toMm(definition.jackHole);
    const jackPocket = footprint(jx, jy, jpw, jph);
    localRod(context, id + "p6Cut" + "jackHole", jx, jy, jackHole, -OVERSHOOT_MM, backD);
    localBox(context, id + "p6Cut" + "jackPocket", jx, jy, jpw, jph, jackWebT, backD);
    checkRoofLayer(context, id, "Jack pocket", fullT, jackWebT, layer);
    cutSteppedBridges(context, id + "p6Cut" + "jackSteps", [roofHole(jx, jy, jackHole, jackHole, true)], jackPocket, jackWebT,
        layer, isShortSideY(jackPocket));

    stage[] = "P3 pot";
    const px = toMm(definition.potX);
    const py = toMm(definition.potY);
    if (abs(px - opening.kx) > 0.01 || abs(py) > 0.01)
        reportFeatureWarning(context, id, "Pot is not at the centre of the plate's half-circle end (x " ~ opening.kx ~ ", y 0)");
    // Pocket and relief are given for a board running down from the pot; turn them for `potBoardRun`.
    const turns = boardTurns(definition.potBoardRun);
    const isTurnedSideways = turns % 2 == 1;
    const ppw = toMm(isTurnedSideways ? definition.potPocketH : definition.potPocketW);
    const pph = toMm(isTurnedSideways ? definition.potPocketW : definition.potPocketH);
    // The amp board is soldered to the pot with its front edge (and the pot frame's tab beside it) ~0.5 proud of the
    // pot's shoulder, so the pocket takes the pot body, its side ear and the board's front end (offset from the pot
    // axis) and keys it against rotation. A printed spacer ring (P11, 0.8 thick, small enough to clear the board edge
    // and tab) on the bushing between the shoulder and the web holds both off the web, so the roof stays one flat
    // level; the optional relief slot (potReliefDepth > 0) lets them pass the shoulder instead, without a spacer.
    const pocketOffset = quarterTurn(toMm(definition.potPocketDx), toMm(definition.potPocketDy), turns);
    const ppx = px + pocketOffset[0];
    const ppy = py + pocketOffset[1];
    const potWebT = toMm(definition.potWebT);
    if (potWebT >= fullT)
        throw regenError("P3 pot web must be thinner than board + flange");
    checkInsidePlug(context, id, "Pot pocket", plug, ppx, ppy, ppw, pph);
    const potHole = toMm(definition.potHole);
    const potPocket = footprint(ppx, ppy, ppw, pph);
    localRod(context, id + "p6Cut" + "potHole", px, py, potHole, -OVERSHOOT_MM, backD);
    localBox(context, id + "p6Cut" + "potPocket", ppx, ppy, ppw, pph, potWebT, backD);
    checkRoofLayer(context, id, "Pot pocket", fullT, potWebT, layer);
    const reliefDepth = toMm(definition.potReliefDepth);
    if (reliefDepth > 0)
    {
        // A strip along the board, across the pocket: at reliefDx beside the axis (for DOWN), turned with the pocket.
        const reliefW = toMm(definition.potReliefWidth);
        const reliefOffset = quarterTurn(toMm(definition.potReliefDx), 0, turns);
        if (reliefDepth >= potWebT - layer)
            throw regenError("P3 pot board relief leaves less than one layer of web");
        const relief = isTurnedSideways
            ? footprint(ppx, py + reliefOffset[1], ppw, reliefW)
            : footprint(px + reliefOffset[0], ppy, reliefW, pph);
        if (abs(relief.xc - ppx) + relief.w / 2 > ppw / 2 + 1e-6 || abs(relief.yc - ppy) + relief.h / 2 > pph / 2 + 1e-6)
            throw regenError("P3 pot board relief must lie inside the pot pocket");
        localBox(context, id + "p6Cut" + "potRelief", relief.xc, relief.yc, relief.w, relief.h, potWebT - reliefDepth, backD);
        checkRoofLayer(context, id, "Pot board relief", fullT, potWebT - reliefDepth, layer);
    }
    const tabDia = toMm(definition.potTabDia);
    // With a tab, the pot's slot runs along the tab's axis so the tab hole lies inside it (layer 1 open there).
    // With a board relief, the slot runs along the relief strip (the board's direction): the first roof layer is
    // then bridged parallel to both, wall to wall along the pocket, so no bridge line ends in the relief.
    const a = definition.potTabAngle;
    const isPotSlotAlongY = tabDia > 0 ? abs(sin(a)) > abs(cos(a))
        : (reliefDepth > 0 ? !isTurnedSideways : isShortSideY(potPocket));
    cutSteppedBridges(context, id + "p6Cut" + "potSteps", [roofHole(px, py, potHole, potHole, true)], potPocket, potWebT,
        layer, isPotSlotAlongY);
    if (tabDia > 0)
    {
        // Blind from the back: the tab hole does not show on the front.
        const r = toMm(definition.potTabOffset);
        const tx = px + r * cos(a);
        const ty = py + r * sin(a);
        const tabDepth = toMm(definition.potTabDepth);
        localRod(context, id + "p6Cut" + "potTab", tx, ty, tabDia, potWebT - tabDepth, backD);
        // The tab hole breaks the layer-2 bridges across the pot slot: layer 2 gets a tab-wide slot across the pot
        // slot (wall to wall of it), layer 3 a tab-wide square, then the round tab hole up to its blind end.
        const across = isPotSlotAlongY ? abs(tx - px) : abs(ty - py);
        if (across + tabDia / 2 > potHole / 2)
            reportFeatureWarning(context, id, "Pot tab hole is not inside the pot's stepped-bridge slot");
        const tabLayers = tabDepth / layer;
        if (tabLayers < 3 - 1e-6 || abs(tabLayers - round(tabLayers)) > 1e-6)
            reportFeatureWarning(context, id, "Pot tab hole depth must be a multiple of the layer height, at least 3 layers");
        const slotSlab = footprint(isPotSlotAlongY ? px : ppx, isPotSlotAlongY ? ppy : py, isPotSlotAlongY ? potHole : ppw,
            isPotSlotAlongY ? pph : potHole);
        cutSteppedBridges(context, id + "p6Cut" + "tabSteps", [roofHole(tx, ty, tabDia, tabDia, true)], slotSlab,
            potWebT - layer, layer, !isPotSlotAlongY);
    }

    checkApart(context, id, "USB and jack pockets", usbRear, footprint(jx, jy, jpw, jph));
    checkApart(context, id, "USB and pot pockets", usbRear, potPocket);
    checkApart(context, id, "Jack and pot pockets", footprint(jx, jy, jpw, jph), potPocket);

    stage[] = "P3 scale";
    const scaleDepth = toMm(definition.scaleDepth);
    if (scaleDepth > 0)
    {
        checkRoofLayer(context, id, "Volume scale recess", fullT, scaleDepth, layer);
        checkInsidePlug(context, id, "Headphone icon", plug, jx, py + HEADPHONE_ICON_V_MM, HEADPHONE_ICON_SIZE_MM[0], HEADPHONE_ICON_SIZE_MM[1]);
        if (py + HEADPHONE_ICON_V_MM - HEADPHONE_ICON_SIZE_MM[1] / 2 < jy + JACK_NUT_CLEAR_MM)
            reportFeatureWarning(context, id, "Headphone icon closer than " ~ JACK_NUT_CLEAR_MM ~ " mm to the jack axis: it runs under the jack nut");
        cutFrontMarks(context, id + "p6Cut" + "scale", px, py, jx, scaleDepth);
    }

    stage[] = "P3 subtract";
    opBoolean(context, id + "p6Subtract", {
                "targets" : bodyQ,
                "tools" : qCreatedBy(id + "p6Cut", EntityType.BODY),
                "operationType" : BooleanOperationType.SUBTRACTION
            });

    stage[] = "P3 pocket mouths";
    chamferPocketMouths(context, id + "p6Mouths", bodyQ, [usbRear, jackPocket, potPocket], fullT);

    stage[] = "P3 place";
    // Screen face: P(u, v, n) = (u, Y0 + v sin(tilt) + n cos(tilt), Z0 + v cos(tilt) - n sin(tilt)).
    const tilt = definition.faceTilt;
    const vc = toMm(definition.p6CentreV);
    const origin = v3(toMm(definition.p6CentreU), toMm(definition.faceBaseY) + vc * sin(tilt), toMm(definition.faceBaseZ) + vc * cos(tilt));
    const outward = vector(0, -cos(tilt), sin(tilt));
    opTransform(context, id + "p6Place", { "bodies" : bodyQ, "transform" : toWorld(coordSystem(origin, vector(1, 0, 0), outward)) });
    setProperty(context, { "entities" : bodyQ, "propertyType" : PropertyType.NAME, "value" : "P3 Front IO plate" });
}

/**
 * Direction the amp board runs from the pot, seen from the front. Seen from the front with the board running down,
 * its PCB is on the left (-x) of the shaft (user's photos, 2026-11-30); turning the pot turns the board with it.
 */
export enum BoardRun
{
    annotation { "Name" : "Down (PCB left of the shaft)" }
    DOWN,
    annotation { "Name" : "Right (PCB below the shaft)" }
    RIGHT,
    annotation { "Name" : "Up (PCB right of the shaft)" }
    UP,
    annotation { "Name" : "Left (PCB above the shaft)" }
    LEFT
}

export enum UsbStyle
{
    annotation { "Name" : "Snap-in flush socket (clips behind web)" }
    SNAP_IN,
    annotation { "Name" : "Screw-ear socket mounted from behind" }
    SCREW_EAR_REAR
}

export enum EarFixing
{
    annotation { "Name" : "M3 countersunk screws from the front" }
    FRONT_CSK,
    annotation { "Name" : "Ears on plate back, M3 inserts from behind" }
    REAR_INSERTS
}

annotation { "Feature Type Name" : "IO plates",
        "Feature Type Description" : "Build B front I/O plate (P3), in installed position." }
export const ioPlates = defineFeature(function(context is Context, id is Id, definition is map)
    precondition
    {
        annotation { "Group Name" : "Shared", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Board thickness t" }
            isLength(definition.boardT, { (millimeter) : [3, 5.16, 20] } as LengthBoundSpec);
            annotation { "Name" : "Fit in laser-cut opening (per side)" }
            isLength(definition.openingFit, { (millimeter) : [0, 0.3, 2] } as LengthBoundSpec);
            annotation { "Name" : "Fit around bought parts (per side)" }
            isLength(definition.partFit, { (millimeter) : [0, 0.2, 2] } as LengthBoundSpec);
            annotation { "Name" : "Rear flange thickness (board + flange on a layer boundary)" }
            isLength(definition.flangeT, { (millimeter) : [1, 3.04, 20] } as LengthBoundSpec);
            annotation { "Name" : "Print layer height (pocket roofs and stepped bridges)" }
            isLength(definition.layerHeight, { (millimeter) : [0.05, 0.2, 0.4] } as LengthBoundSpec);
        }

        annotation { "Group Name" : "P3 placement", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Screen face base Y (edge C)" }
            isLength(definition.faceBaseY, { (millimeter) : [-1000, 0, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Screen face base Z (edge C)" }
            isLength(definition.faceBaseZ, { (millimeter) : [-1000, 98.3, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Screen face tilt from vertical" }
            isAngle(definition.faceTilt, { (degree) : [0, 20, 80] } as AngleBoundSpec);
            annotation { "Name" : "P3 opening width (u; left end a half circle round the knob)" }
            isLength(definition.p6OpeningW, { (millimeter) : [10, 87, 300] } as LengthBoundSpec);
            annotation { "Name" : "P3 opening height (v)" }
            isLength(definition.p6OpeningH, { (millimeter) : [10, 35, 300] } as LengthBoundSpec);
            annotation { "Name" : "P3 opening centre u" }
            isLength(definition.p6CentreU, { (millimeter) : [0, 64, 1000] } as LengthBoundSpec);
            annotation { "Name" : "P3 opening centre v" }
            isLength(definition.p6CentreV, { (millimeter) : [0, 27.5, 1000] } as LengthBoundSpec);
            annotation { "Name" : "P3 opening right corner radius" }
            isLength(definition.p6CornerR, { (millimeter) : [0.5, 6, 50] } as LengthBoundSpec);
        }

        annotation { "Group Name" : "P3 plate", "Collapsed By Default" : true }
        {
            annotation { "Name" : "P3 flange width beyond the opening (all round)" }
            isLength(definition.p6Flange, { (millimeter) : [0, 3, 50] } as LengthBoundSpec);
            annotation { "Name" : "Front marks recess depth: scale, OFF, headphone icon (0 = none; colour change this far below the face)" }
            isLength(definition.scaleDepth, { (millimeter) : [0, 0.6, 2] } as LengthBoundSpec);
            annotation { "Name" : "Crush rib height (0 = none)" }
            isLength(definition.ribHeight, { (millimeter) : [0, 0.5, 0.8] } as LengthBoundSpec);
        }

        annotation { "Group Name" : "P3 USB-A socket (snap-in measured 2026-12-08)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "USB socket style" }
            definition.usbStyle is UsbStyle;
            if (definition.usbStyle == UsbStyle.SNAP_IN)
            {
                annotation { "Name" : "Snap-in centre x (from plate centre)" }
                isLength(definition.snapX, { (millimeter) : [-100, 26.5, 100] } as LengthBoundSpec);
                annotation { "Name" : "Snap-in centre y (from plate centre)" }
                isLength(definition.snapY, { (millimeter) : [-100, 0, 100] } as LengthBoundSpec);
                annotation { "Name" : "Snap-in cutout width (clips squeezed 25.5, frame 28)" }
                isLength(definition.snapCutW, { (millimeter) : [5, 26, 60] } as LengthBoundSpec);
                annotation { "Name" : "Snap-in cutout height (body 11.5, teeth 12.7: they bite 0.25 per side)" }
                isLength(definition.snapCutH, { (millimeter) : [5, 12.2, 60] } as LengthBoundSpec);
                annotation { "Name" : "Snap-in web = clip grip thickness (clip tips 1.2 behind the frame when relaxed)" }
                isLength(definition.snapWebT, { (millimeter) : [0.8, 1.4, 6] } as LengthBoundSpec);
                annotation { "Name" : "Clip room behind web, each side in x" }
                isLength(definition.snapClipRoomU, { (millimeter) : [0, 1.5, 10] } as LengthBoundSpec);
                annotation { "Name" : "Clip room behind web, each side in y (guess)" }
                isLength(definition.snapClipRoomV, { (millimeter) : [0, 0, 10] } as LengthBoundSpec);
                annotation { "Name" : "Bezel width" }
                isLength(definition.bezelW, { (millimeter) : [5, 28, 60] } as LengthBoundSpec);
                annotation { "Name" : "Bezel height (photo estimate)" }
                isLength(definition.bezelH, { (millimeter) : [5, 18, 60] } as LengthBoundSpec);
                annotation { "Name" : "Bezel front recess depth (0 = none, max ~2)" }
                isLength(definition.bezelRecessDepth, { (millimeter) : [0, 0, 3] } as LengthBoundSpec);
            }
            else
            {
                annotation { "Name" : "Screw-ear centre x (from plate centre)" }
                isLength(definition.earX, { (millimeter) : [-100, -1, 100] } as LengthBoundSpec);
                annotation { "Name" : "Screw-ear centre y (from plate centre)" }
                isLength(definition.earY, { (millimeter) : [-100, -8, 100] } as LengthBoundSpec);
                annotation { "Name" : "Snout width (guess)" }
                isLength(definition.snoutW, { (millimeter) : [5, 17, 50] } as LengthBoundSpec);
                annotation { "Name" : "Snout height (guess)" }
                isLength(definition.snoutH, { (millimeter) : [3, 9, 50] } as LengthBoundSpec);
                annotation { "Name" : "Ear hole pitch (guess)" }
                isLength(definition.earPitch, { (millimeter) : [10, 30, 80] } as LengthBoundSpec);
                annotation { "Name" : "Ear flange width (guess)" }
                isLength(definition.earFlangeW, { (millimeter) : [5, 38, 80] } as LengthBoundSpec);
                annotation { "Name" : "Ear flange height (guess)" }
                isLength(definition.earFlangeH, { (millimeter) : [3, 12, 50] } as LengthBoundSpec);
                annotation { "Name" : "Ear fixing" }
                definition.earFixing is EarFixing;
                if (definition.earFixing == EarFixing.FRONT_CSK)
                {
                    annotation { "Name" : "Snout length = web thickness (guess)" }
                    isLength(definition.snoutLength, { (millimeter) : [1, 2.5, 6] } as LengthBoundSpec);
                    annotation { "Name" : "Screw clearance hole" }
                    isLength(definition.cskHole, { (millimeter) : [2, 3.4, 6] } as LengthBoundSpec);
                    annotation { "Name" : "Countersink head diameter (90 deg)" }
                    isLength(definition.cskHeadDia, { (millimeter) : [3, 6.4, 12] } as LengthBoundSpec);
                }
                else
                {
                    annotation { "Name" : "Heat-set insert hole diameter" }
                    isLength(definition.insertDia, { (millimeter) : [2, 4.7, 10] } as LengthBoundSpec);
                    annotation { "Name" : "Heat-set insert hole depth" }
                    isLength(definition.insertDepth, { (millimeter) : [2, 6, 20] } as LengthBoundSpec);
                    annotation { "Name" : "Plug tunnel width (fits plug bodies)" }
                    isLength(definition.tunnelW, { (millimeter) : [5, 20, 50] } as LengthBoundSpec);
                    annotation { "Name" : "Plug tunnel height (fits plug bodies)" }
                    isLength(definition.tunnelH, { (millimeter) : [3, 10.5, 50] } as LengthBoundSpec);
                }
            }
        }

        // Jack defaults: PJ-341 (Tayda A-6684-3): M8 x 0.75 thread 4.5 long, 2.0 nut, body 10.6 x 9.0 x 13.0 + lugs.
        // PJ-324M alternative: hole 6.3, web 1.6 (3.5 thread - 1.5 nut, max 1.8), pocket 12.4 x 9.6.
        annotation { "Group Name" : "P3 3.5 mm jack", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Jack centre x" }
            isLength(definition.jackX, { (millimeter) : [-100, 4.5, 100] } as LengthBoundSpec);
            annotation { "Name" : "Jack centre y" }
            isLength(definition.jackY, { (millimeter) : [-100, 0, 100] } as LengthBoundSpec);
            annotation { "Name" : "Jack bushing hole" }
            isLength(definition.jackHole, { (millimeter) : [2, 8.2, 20] } as LengthBoundSpec);
            annotation { "Name" : "Jack web (max = thread length 4 - nut 2; 1.6 leaves the nut 0.4 spare)" }
            isLength(definition.jackWebT, { (millimeter) : [0.8, 1.6, 10] } as LengthBoundSpec);
            annotation { "Name" : "Jack rear pocket width (body + clearance)" }
            isLength(definition.jackPocketW, { (millimeter) : [0, 11.4, 50] } as LengthBoundSpec);
            annotation { "Name" : "Jack rear pocket height (body + clearance)" }
            isLength(definition.jackPocketH, { (millimeter) : [0, 9.8, 50] } as LengthBoundSpec);
        }

        annotation { "Group Name" : "P3 volume pot", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Pot centre x" }
            isLength(definition.potX, { (millimeter) : [-100, -26, 100] } as LengthBoundSpec);
            annotation { "Name" : "Pot centre y" }
            isLength(definition.potY, { (millimeter) : [-100, 0, 100] } as LengthBoundSpec);
            annotation { "Name" : "Pot bushing hole" }
            isLength(definition.potHole, { (millimeter) : [2, 7.2, 20] } as LengthBoundSpec);
            annotation { "Name" : "Pot web (max ~3; pocket roof on a layer boundary)" }
            isLength(definition.potWebT, { (millimeter) : [0.8, 1.4, 10] } as LengthBoundSpec);
            annotation { "Name" : "Direction the amp board runs from the pot (front view)", "Default" : BoardRun.RIGHT }
            definition.potBoardRun is BoardRun;
            annotation { "Name" : "Pot rear pocket width (pot body + amp board front end)" }
            isLength(definition.potPocketW, { (millimeter) : [0, 18.6, 50] } as LengthBoundSpec);
            annotation { "Name" : "Pot rear pocket height (pot body + amp board front end)" }
            isLength(definition.potPocketH, { (millimeter) : [0, 29.5, 50] } as LengthBoundSpec);
            annotation { "Name" : "Pot pocket centre x from the pot axis (board running down; turned with it)" }
            isLength(definition.potPocketDx, { (millimeter) : [-30, -0.8, 30] } as LengthBoundSpec);
            annotation { "Name" : "Pot pocket centre y from the pot axis (board running down; turned with it)" }
            isLength(definition.potPocketDy, { (millimeter) : [-30, -8.25, 30] } as LengthBoundSpec);
            annotation { "Name" : "Amp board relief in the web: centre x from the pot axis" }
            isLength(definition.potReliefDx, { (millimeter) : [-30, -6.3, 30] } as LengthBoundSpec);
            annotation { "Name" : "Amp board relief width (board 1.6 + the pot frame tab beside it + clearance)" }
            isLength(definition.potReliefWidth, { (millimeter) : [0.5, 3.6, 10] } as LengthBoundSpec);
            annotation { "Name" : "Amp board relief depth into the web (0 = none: P11 spacer ring on the bushing)" }
            isLength(definition.potReliefDepth, { (millimeter) : [0, 0, 5] } as LengthBoundSpec);
            annotation { "Name" : "Pot anti-rotation tab hole dia (0 = none)" }
            isLength(definition.potTabDia, { (millimeter) : [0, 0, 6] } as LengthBoundSpec);
            annotation { "Name" : "Pot tab offset from shaft axis" }
            isLength(definition.potTabOffset, { (millimeter) : [2, 7, 20] } as LengthBoundSpec);
            annotation { "Name" : "Pot tab direction (0 = +x, 90 = up)" }
            isAngle(definition.potTabAngle, { (degree) : [-180, 90, 180] } as AngleBoundSpec);
            annotation { "Name" : "Pot tab hole depth into the web" }
            isLength(definition.potTabDepth, { (millimeter) : [0.2, 1.2, 5] } as LengthBoundSpec);
        }
    }
    {
        var stage = new box("start");
        try
        {
            buildFrontPlate(context, id, definition, stage);
        }
        catch (e)
        {
            throw regenError("IO plates failed at step '" ~ stage[] ~ "': " ~ toString(e));
        }
    });
