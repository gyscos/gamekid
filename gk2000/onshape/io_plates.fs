FeatureScript 3132;
import(path : "onshape/std/geometry.fs", version : "3132.0");

/*
 * Build B screen unit: front I/O plate P3, in the tilted screen face U4 (feature `ioPlates`), and the rear USB-C
 * power inlet P7a / P7b (feature `usbcInlet`, further down; it has its own frame and helpers).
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
/** mm from the jack axis that the jack nut covers (8 across flats: 4.6 to a corner) plus 1 of margin. */
const JACK_NUT_CLEAR_MM = 5.6;
/** mm: 45 deg lead-in where a screw enters a printed part, and at heat-set insert mouths. */
const SCREW_LEAD_IN_MM = 0.5;
const INSERT_LEAD_IN_MM = 0.4;
/** mm: 45 deg chamfer on bed-face mouths that something is pushed into (elephant's foot would narrow them). */
const BED_MOUTH_CHAMFER_MM = 0.4;
/** mm: fillet radius for edges that are vertical in print. */
const PRINT_EDGE_RADIUS_MM = 1;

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

        annotation { "Group Name" : "P3 USB-A socket (all sizes are guesses until measured)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "USB socket style" }
            definition.usbStyle is UsbStyle;
            if (definition.usbStyle == UsbStyle.SNAP_IN)
            {
                annotation { "Name" : "Snap-in centre x (from plate centre)" }
                isLength(definition.snapX, { (millimeter) : [-100, 26.5, 100] } as LengthBoundSpec);
                annotation { "Name" : "Snap-in centre y (from plate centre)" }
                isLength(definition.snapY, { (millimeter) : [-100, 0, 100] } as LengthBoundSpec);
                annotation { "Name" : "Snap-in cutout width (guess)" }
                isLength(definition.snapCutW, { (millimeter) : [5, 22, 60] } as LengthBoundSpec);
                annotation { "Name" : "Snap-in cutout height (guess)" }
                isLength(definition.snapCutH, { (millimeter) : [5, 18, 60] } as LengthBoundSpec);
                annotation { "Name" : "Snap-in web = clip grip thickness (guess, 1-3)" }
                isLength(definition.snapWebT, { (millimeter) : [0.8, 2, 6] } as LengthBoundSpec);
                annotation { "Name" : "Clip room behind web, each side in x (guess)" }
                isLength(definition.snapClipRoomU, { (millimeter) : [0, 3, 10] } as LengthBoundSpec);
                annotation { "Name" : "Clip room behind web, each side in y (guess)" }
                isLength(definition.snapClipRoomV, { (millimeter) : [0, 0, 10] } as LengthBoundSpec);
                annotation { "Name" : "Bezel width (guess)" }
                isLength(definition.bezelW, { (millimeter) : [5, 25, 60] } as LengthBoundSpec);
                annotation { "Name" : "Bezel height (guess)" }
                isLength(definition.bezelH, { (millimeter) : [5, 22, 60] } as LengthBoundSpec);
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
            annotation { "Name" : "Jack web (max = thread length - nut)" }
            isLength(definition.jackWebT, { (millimeter) : [0.8, 2.0, 10] } as LengthBoundSpec);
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

// ================================================================================================ P7a USB-C inlet

/*
 * P7a USB-C inlet insert + P7b inlet clamp: a printed cradle bolted to U6 that holds a USB-C PD trigger board
 * (no mounting holes) with its receptacle facing out through a plain hole in U7.
 *
 * Inlet frame (mm): x = X - inletX, d = backY - Y (depth into the unit from U7's outer face), z = Z - inletZ.
 * The receptacle axis is the d axis. Along d:
 *  - nose (d 0 .. U7 thickness): sits in the U7 hole (nose + clearance per side, in the shell), face flush at
 *    d = 0 with the overmold counterbore (depth = recess), the receptacle opening and a 45 deg face chamfer. U7
 *    lifts off straight backwards over it;
 *  - cradle body, standing on U6 (2 M3 bolts from below into heat-set inserts): a U-channel prism for the PCB,
 *    which rests on narrow side rails (`pcbMargin`, starting `railStart` behind the PCB front edge, clear of the
 *    receptacle's legs) with the bottom components hanging in a relief, open on top; the receptacle in its
 *    opening locates the front. It fills the gap in the bottom back cleat up to U7's inner face (U7 stop);
 *  - backstop bumps behind the PCB rear edge take the plug-in force. Pull-out puts the PCB front edge and the
 *    receptacle shell against the front wall around the opening; inside the counterbore that web is only
 *    `usbOverhang` thick, so a sill under the PCB front edge, between the receptacle legs (`sillLength` flat, then
 *    a 45 deg ramp; `sillWidth` 0 = none), stiffens it;
 *  - above the receptacle tunnel, the open-topped channel closes into the nose with a 45 deg gable: its walls
 *    converge from just behind the receptacle shell (clear of the top components) to a ridge inside the nose,
 *    so the nose top carries a V notch behind its face;
 *  - the channel ends just behind the backstop bumps (`tailLength`), as far back as the rear U6 bolt's insert
 *    needs: the output wires leave the terminal block straight back over the rear end, on to the buck converter
 *    right behind (no tie: short run, nothing pulls on them).
 *    Optional (`tieWidth` > 0): a straight zip tie tunnel along x under the floor near the rear end, open at both
 *    side faces; above it the walls and rails are cut down to the floor (45 deg ramp in front, a short
 *    full-height stub behind), so the tie goes straight through, up both sides and closes over the wires.
 * The board slides in from the rear over the bumps (its rear end lifts by the bump height), then P7b, a strap
 * screwed to the right shoulder (1 M3 into an insert), presses the PCB edge margins as a preloaded cantilever.
 * The terminal screws stay open from above and the wire entries open towards the rear.
 *
 * Print (no supports): P7a on its back, rear end (d = max) on the bed, face up (print up = -d). Going up, sections
 * only shrink or grow at 45 deg (tail wall ramp, shoulder taper, top lip behind the nose, nose roof gable, wedges
 * beside the receptacle at the PCB stop, sill ramp, bump ramps); the insert holes (and the optional zip tie
 * tunnel) are horizontal holes peaked upwards. The only flat roof left is the PCB stop web around the receptacle
 * opening (ledges under 1.5 mm, held by the walls, the sill and the wedges), with a one-layer stepped bridge: the
 * window runs wall to wall in that layer, so no bridge line ends in it.
 * P7b: top face down.
 */

/** mm: vertical room above / below the board's component envelopes. */
const INLET_COMPONENT_CLEARANCE_MM = 0.3;
/** mm: minimum wall in front of the PCB edge outside the counterbore (usbOverhang + recess). */
const INLET_MIN_FRONT_WALL_MM = 1.2;
const INLET_MIN_WALL_MM = 2.4;
const INLET_INSERT_WALL_MM = 1.6;
/** mm: floor bar between the wire relief and the zip tie tunnel, and between the tunnel and the rear end. */
const INLET_TIE_BAR_MM = 2.4;

/** World point (with units) of inlet-frame coordinates (x, d, z), mm. */
function inletPoint(f is map, x is number, d is number, z is number) returns Vector
{
    return vector(f.x0 + x, f.y0 - d, f.z0 + z) * millimeter;
}

function inletBox(context is Context, id is Id, f is map, x0 is number, x1 is number, d0 is number, d1 is number,
    z0 is number, z1 is number)
{
    fCuboid(context, id, { "corner1" : inletPoint(f, x0, d0, z0), "corner2" : inletPoint(f, x1, d1, z1) });
}

/** Cylinder along z at (x, d). */
function inletRod(context is Context, id is Id, f is map, x is number, d is number, dia is number, z0 is number,
    z1 is number)
{
    fCylinder(context, id, {
                "bottomCenter" : inletPoint(f, x, d, z0),
                "topCenter" : inletPoint(f, x, d, z1),
                "radius" : dia / 2 * millimeter
            });
}

/** Closed polygon sketch on `sketchPlane` (sketch coordinates `points`, mm); returns its region query. */
function inletPolygonSketch(context is Context, id is Id, sketchPlane is Plane, points is array) returns Query
{
    var sketch = newSketchOnPlane(context, id, { "sketchPlane" : sketchPlane });
    var pts = [];
    for (var p in points)
    {
        const pt = vector(p[0], p[1]) * millimeter;
        if (size(pts) == 0 || norm(pt - pts[size(pts) - 1]) > 1e-6 * millimeter)
            pts = append(pts, pt); // drop repeated vertices
    }
    skPolyline(sketch, "poly", { "points" : append(pts, pts[0]) });
    skSolve(sketch);
    return qSketchRegion(id);
}

/** Extrudes the closed polygon drawn on `sketchPlane` (sketch coordinates `points`, mm) by `depth` along its normal. */
function inletExtrude(context is Context, id is Id, sketchPlane is Plane, points is array, depth is number)
{
    const region = inletPolygonSketch(context, id + "sketch", sketchPlane, points);
    opExtrude(context, id + "extrude", {
                "entities" : region,
                "direction" : sketchPlane.normal,
                "endBound" : BoundingType.BLIND,
                "endDepth" : depth * millimeter
            });
    opDeleteBodies(context, id + "deleteSketch", { "entities" : qCreatedBy(id + "sketch", EntityType.BODY) });
}

/** Sketch plane perpendicular to the receptacle axis at depth d, sketch coordinates (x, z), normal +d. */
function inletPlaneXZ(f is map, d is number) returns Plane
{
    return plane(inletPoint(f, 0, d, 0), vector(0, -1, 0), vector(1, 0, 0));
}

/** Prism of the (x, d) polygon `points` from z0 to z1. */
function inletPrismXD(context is Context, id is Id, f is map, points is array, z0 is number, z1 is number)
{
    // Normal +Z, sketch x = +X, so sketch y = +Y and sketch (a, b) = (x, -d).
    const sketchPlane = plane(inletPoint(f, 0, 0, z0), vector(0, 0, 1), vector(1, 0, 0));
    inletExtrude(context, id, sketchPlane, mapArray(points, function(p)
            {
                return [p[0], -p[1]];
            }), z1 - z0);
}

/** Prism of the (z, d) polygon `points` from x0 to x1. */
function inletPrismZD(context is Context, id is Id, f is map, points is array, x0 is number, x1 is number)
{
    // Normal +X, sketch x = +Y, so sketch y = +Z and sketch (a, b) = (-d, z).
    const sketchPlane = plane(inletPoint(f, x0, 0, 0), vector(1, 0, 0), vector(0, 1, 0));
    inletExtrude(context, id, sketchPlane, mapArray(points, function(p)
            {
                return [-p[1], p[0]];
            }), x1 - x0);
}

/**
 * Hole along z at (x, d) from z0 to z1, printed horizontal (up = -d): a flat-topped teardrop, i.e. the cylinder plus
 * its two 45 deg tangents towards -d, cut flat at the circle's top (a 0.83 r bridge). If `mouthZ` is given (z0 or
 * z1), a 45 deg lead-in cone `leadIn` deep opens the hole there.
 */
function inletTeardrop(context is Context, id is Id, f is map, x is number, d is number, dia is number, z0 is number,
    z1 is number, mouthZ, leadIn is number)
{
    const r = dia / 2;
    const t = r / sqrt(2);
    const flatHalf = r * (sqrt(2) - 1);
    fCylinder(context, id + "round", {
                "bottomCenter" : inletPoint(f, x, d, z0),
                "topCenter" : inletPoint(f, x, d, z1),
                "radius" : r * millimeter
            });
    inletPrismXD(context, id + "peak", f, [[x - t, d - t], [x - flatHalf, d - r], [x + flatHalf, d - r], [x + t, d - t],
            [x, d]], z0, z1);
    if (mouthZ == undefined || leadIn <= 0)
        return;
    // The material lies on the hole's long side of the mouth (the hole starts just outside the face).
    const into = mouthZ - z0 < z1 - mouthZ ? 1 : -1;
    fCone(context, id + "leadIn", {
                "topCenter" : inletPoint(f, x, d, mouthZ - into * 0.5),
                "topRadius" : (r + leadIn + 0.5) * millimeter,
                "bottomCenter" : inletPoint(f, x, d, mouthZ + into * leadIn),
                "bottomRadius" : r * millimeter
            });
}

/** Convex counter-clockwise polygon grown by `offset` (mm) along every edge normal. */
function inletOffsetPolygon(points is array, offset is number) returns array
{
    const n = size(points);
    var result = [];
    for (var i = 0; i < n; i += 1)
    {
        const prev = points[(i + n - 1) % n];
        const cur = points[i];
        const next = points[(i + 1) % n];
        const n1 = normalize(vector(cur[1] - prev[1], prev[0] - cur[0]));
        const n2 = normalize(vector(next[1] - cur[1], cur[0] - next[0]));
        const shift = (n1 + n2) * (offset / (1 + dot(n1, n2)));
        result = append(result, [cur[0] + shift[0], cur[1] + shift[1]]);
    }
    return result;
}

/** Counter-clockwise (x, z) rectangle. */
function inletRect(halfW is number, z0 is number, z1 is number) returns array
{
    return [[-halfW, z0], [halfW, z0], [halfW, z1], [-halfW, z1]];
}

/** Derived inlet dimensions (mm, inlet frame). */
function inletGeometry(definition is map) returns map
{
    var g = {};
    g.backT = toMm(definition.backThickness);
    g.recess = toMm(definition.recess);
    g.pcbW = toMm(definition.pcbWidth);
    g.margin = toMm(definition.pcbMargin);
    g.fit = toMm(definition.boardFit);
    g.dPcbFront = g.recess + toMm(definition.usbOverhang);
    g.dPcbRear = g.dPcbFront + toMm(definition.pcbLength);
    g.dShellRear = g.recess + toMm(definition.usbLength);
    g.dTerminalFront = g.dPcbRear - toMm(definition.terminalDepth);
    g.zPcbTop = -toMm(definition.usbAxisAbovePcb);
    g.zPcbBot = g.zPcbTop - toMm(definition.pcbThickness);
    g.zRelief = g.zPcbBot - toMm(definition.bottomHeight) - INLET_COMPONENT_CLEARANCE_MM;
    g.zNoseRoof = toMm(definition.usbHeight) / 2 + INLET_COMPONENT_CLEARANCE_MM;
    g.zSeat = g.zPcbTop + max(toMm(definition.topHeight), g.zNoseRoof - g.zPcbTop) + INLET_COMPONENT_CLEARANCE_MM;
    g.zBase = toMm(definition.floorZ) - toMm(definition.inletZ);
    g.zCleatTop = toMm(definition.cleatTopZ) - toMm(definition.inletZ);
    g.noseHalfW = toMm(definition.inletNoseWidth) / 2;
    g.noseHalfH = toMm(definition.inletNoseHeight) / 2;
    g.chLo = g.pcbW / 2 + g.fit; // PCB slot half-width
    g.chUp = max(g.pcbW, toMm(definition.terminalWidth)) / 2 + g.fit; // above the PCB
    g.reliefHalf = g.pcbW / 2 - g.margin;
    g.wallOuter = g.chUp + toMm(definition.wallThickness); // right wall; the left wall runs flush with the nose
    g.insR = toMm(definition.insertDiameter) / 2;
    g.xClampInsert = g.chUp + INLET_INSERT_WALL_MM + g.insR;
    g.shoulderOuter = g.xClampInsert + g.insR + INLET_INSERT_WALL_MM;
    g.dRailStart = g.dPcbFront + toMm(definition.railStart);
    g.dClamp = g.dPcbFront + toMm(definition.clampOffset);
    g.dCleatEnd = g.backT + toMm(definition.cleatDepth);
    g.dShoulderEnd = max(g.dClamp + g.insR + INLET_INSERT_WALL_MM, g.dCleatEnd);
    g.dStop = g.dPcbRear + g.fit;
    g.dWallEnd = g.dStop + toMm(definition.backstopLength) + toMm(definition.backstopRamp);
    g.dEnd = g.dWallEnd + toMm(definition.tailLength);
    // Nose roof gable: full channel width behind dRoof, ridge at dRoofApex. dRoof keeps the gable walls
    // INLET_COMPONENT_CLEARANCE_MM clear of the top components (from dShellRear, half-width reliefHalf) and of P7b.
    g.dRoof = min(g.dShellRear + g.chUp - g.reliefHalf - 2 * INLET_COMPONENT_CLEARANCE_MM,
            g.dClamp - toMm(definition.clampWidth) / 2 - INLET_COMPONENT_CLEARANCE_MM);
    g.dRoofApex = g.dRoof - g.chUp;
    // Optional zip tie tunnel along x under the floor (tieWidth 0 = none; d0..d1, z0..z1, 45 deg peak of tiePeak
    // towards -d); above it the walls and rails are cut down to zRelief, with a 45 deg ramp back up to zSeat that
    // starts at dTailRamp.
    g.hasTie = toMm(definition.tieWidth) > 0;
    g.tieD1 = g.dEnd - INLET_TIE_BAR_MM;
    g.tieD0 = g.tieD1 - toMm(definition.tieWidth);
    g.tieZ1 = g.zRelief - INLET_TIE_BAR_MM;
    g.tieZ0 = g.tieZ1 - toMm(definition.tieHeight);
    g.tiePeak = toMm(definition.tieHeight) / 2;
    g.dTailRamp = g.tieD0 - (g.zSeat - g.zRelief);
    g.bolts = [toMm(definition.backY) - toMm(definition.inletBoltY1), toMm(definition.backY) - toMm(definition.inletBoltY2)];
    return g;
}

function checkInletGeometry(context is Context, id is Id, definition is map, g is map)
{
    if (toMm(definition.usbOverhang) + g.recess < INLET_MIN_FRONT_WALL_MM - 1e-9)
        throw regenError("P7a: wall in front of the PCB (usbOverhang + recess) is below " ~ INLET_MIN_FRONT_WALL_MM ~ " mm: increase the recess");
    if (g.zBase >= -g.noseHalfH)
        throw regenError("P7a: the nose must sit above U6 (inlet Z too low)");
    if (g.wallOuter > g.noseHalfW)
        throw regenError("P7a: cradle walls are wider than the nose; widen the nose");
    const cbHalfW = toMm(definition.overmoldWidth) / 2;
    const cbHalfH = toMm(definition.overmoldHeight) / 2;
    const rimX = g.noseHalfW - cbHalfW - toMm(definition.faceChamfer);
    const rimZ = g.noseHalfH - cbHalfH - toMm(definition.faceChamfer);
    if (min(rimX, rimZ) < INLET_INSERT_WALL_MM)
        reportFeatureWarning(context, id, "P7a face rim around the counterbore is under " ~ INLET_INSERT_WALL_MM ~ " mm");
    if (g.noseHalfW - g.chUp < INLET_MIN_WALL_MM || g.noseHalfH - g.zNoseRoof < INLET_MIN_WALL_MM
        || g.zRelief + g.noseHalfH < INLET_MIN_WALL_MM - 1e-9)
        reportFeatureWarning(context, id, "P7a nose walls around the board tunnel are under " ~ INLET_MIN_WALL_MM ~ " mm (bottom " ~ (g.zRelief + g.noseHalfH) ~ ")");
    for (var d in g.bolts)
    {
        if (d - g.insR - INLET_INSERT_WALL_MM < g.backT - 1e-9 || d + g.insR + INLET_INSERT_WALL_MM > g.dEnd + 1e-9)
            reportFeatureWarning(context, id, "P7a U6 bolt at d " ~ d ~ " is outside the cradle base");
        const insertTop = g.zBase + toMm(definition.insertDepth);
        if (insertTop > g.zRelief - INLET_INSERT_WALL_MM)
            reportFeatureWarning(context, id, "P7a U6 insert reaches the board relief");
        if (g.hasTie && d + g.insR + INLET_INSERT_WALL_MM > g.tieD0 - g.tiePeak && insertTop > g.tieZ0 - INLET_INSERT_WALL_MM)
            reportFeatureWarning(context, id, "P7a U6 insert at d " ~ d ~ " runs into the zip tie tunnel");
    }
    const stopLayers = (g.dEnd - g.dPcbFront) / toMm(definition.layerHeight);
    if (abs(stopLayers - round(stopLayers)) > 1e-6)
        reportFeatureWarning(context, id, "P7a PCB stop face is not on a print layer boundary (stepped bridge over the window)");
    if (g.dRoofApex < g.dPcbFront + INLET_MIN_FRONT_WALL_MM)
        reportFeatureWarning(context, id, "P7a nose roof gable reaches the PCB stop web (ridge at d " ~ g.dRoofApex ~ ")");
    if (g.hasTie && g.tieD0 < g.dWallEnd)
        reportFeatureWarning(context, id, "P7a zip tie tunnel overlaps the backstop bumps: lengthen the tail");
    if (g.hasTie && g.dTailRamp < g.dPcbRear)
        reportFeatureWarning(context, id, "P7a tail wall ramp starts beside the board (d " ~ g.dTailRamp ~ "): lengthen the tail");
    const clampW = toMm(definition.clampWidth);
    if (g.dClamp + clampW / 2 > g.dTerminalFront - 0.5)
        reportFeatureWarning(context, id, "P7b clamp overlaps the screw terminal block (move it forward)");
    // Width of the cradle in the bottom back cleat zone vs the gap cut in that cleat (shell parameters).
    const gapMargin = 0.3;
    if (g.noseHalfW > toMm(definition.inletCleatGapLeft) - gapMargin || g.shoulderOuter > toMm(definition.inletCleatGapRight) - gapMargin)
        reportFeatureWarning(context, id, "P7a is wider than the bottom back cleat gap (left " ~ g.noseHalfW ~ ", right " ~ g.shoulderOuter ~ ")");
}

/** Cutter for the 45 deg face chamfer `width` around the opening `outline` ((x, z) at the face, convex, CCW). */
function inletFaceChamfer(context is Context, id is Id, f is map, outline is array, width is number)
{
    // Ruled between the outline grown by width + front at d = -front and the outline itself at d = width.
    const front = 0.5;
    const r0 = inletPolygonSketch(context, id + "front", inletPlaneXZ(f, -front), inletOffsetPolygon(outline, width + front));
    const r1 = inletPolygonSketch(context, id + "back", inletPlaneXZ(f, width), outline);
    opLoft(context, id + "loft", { "profileSubqueries" : [r0, r1], "bodyType" : ToolBodyType.SOLID });
    opDeleteBodies(context, id + "deleteSketches", {
                "entities" : qUnion([qCreatedBy(id + "front", EntityType.BODY), qCreatedBy(id + "back", EntityType.BODY)])
            });
}

function buildInletInsert(context is Context, id is Id, definition is map, f is map, g is map) returns Query
{
    // Outer body: nose; U-channel prism from U7's inner face to the rear end (left wall flush with the nose);
    // right shoulder (clamp insert, cleat-gap filler) with a 45 deg rear taper; 45 deg top lip up to the nose.
    const bodyId = id + "body";
    const noseTop = g.noseHalfH;
    inletBox(context, bodyId + "nose", f, -g.noseHalfW, g.noseHalfW, 0, g.backT, -g.noseHalfH, noseTop);
    inletBox(context, bodyId + "cradle", f, -g.noseHalfW, g.wallOuter, g.backT, g.dEnd, g.zBase, g.zSeat);
    const taper = g.shoulderOuter - g.wallOuter;
    inletPrismXD(context, bodyId + "shoulder", f, [[g.wallOuter - 0.01, g.backT], [g.shoulderOuter, g.backT],
            [g.shoulderOuter, g.dShoulderEnd], [g.wallOuter - 0.01, g.dShoulderEnd + taper]], g.zBase, g.zSeat);
    if (noseTop > g.zSeat)
        inletPrismZD(context, bodyId + "lip", f, [[g.zSeat - 0.01, g.backT], [noseTop, g.backT],
                [g.zSeat - 0.01, g.backT + noseTop - g.zSeat + 0.01]], -g.noseHalfW, g.shoulderOuter);
    opBoolean(context, id + "union", {
                "tools" : qCreatedBy(bodyId, EntityType.BODY),
                "operationType" : BooleanOperationType.UNION
            });
    // The merged body, whichever operation it is attributed to.
    const insert = qUnion([qCreatedBy(bodyId, EntityType.BODY), qCreatedBy(id + "add", EntityType.BODY)]);

    // Cutters.
    const cutId = id + "cut";
    const far = 100;
    // PCB slot + receptacle tunnel from the PCB stop to the rear end; above it the channel, open on top, whose
    // walls converge at 45 deg into a ridge (gable roof) inside the nose.
    inletBox(context, cutId + "tunnel", f, -g.chLo, g.chLo, g.dPcbFront, g.dEnd + 1, g.zPcbBot, g.zNoseRoof);
    inletPrismXD(context, cutId + "channel", f, [[-g.chUp, g.dEnd + 1], [g.chUp, g.dEnd + 1], [g.chUp, g.dRoof],
            [0, g.dRoofApex], [-g.chUp, g.dRoof]], g.zPcbTop + INLET_COMPONENT_CLEARANCE_MM, far);
    inletBox(context, cutId + "relief", f, -g.reliefHalf, g.reliefHalf, g.dPcbFront, g.dEnd + 1, g.zRelief, g.zPcbBot + 0.01);
    // No rails under the receptacle (its through-hole legs): full-width relief there.
    inletBox(context, cutId + "frontRelief", f, -g.chLo, g.chLo, g.dPcbFront, g.dRailStart, g.zRelief, g.zPcbBot + 0.01);
    const cbHalfW = toMm(definition.overmoldWidth) / 2;
    const cbHalfH = toMm(definition.overmoldHeight) / 2;
    inletBox(context, cutId + "counterbore", f, -cbHalfW, cbHalfW, -1, g.recess, -cbHalfH, cbHalfH);
    const chamfer = toMm(definition.faceChamfer);
    if (chamfer > 0)
        inletFaceChamfer(context, cutId + "chamfer", f, inletRect(cbHalfW, -cbHalfH, cbHalfH), chamfer);
    const usbClr = toMm(definition.usbClearance);
    const openHalfW = toMm(definition.usbWidth) / 2 + usbClr;
    const openHalfH = toMm(definition.usbHeight) / 2 + usbClr;
    inletBox(context, cutId + "opening", f, -openHalfW, openHalfW, -1, g.dPcbFront + 1, -openHalfH, openHalfH);
    // Stepped bridge over the receptacle window (printed on the back, up = -d): in the first layer in front of the
    // PCB stop face the window runs wall to wall across the PCB slot, so that layer's bridge lines (along x) end on
    // the channel walls instead of in the window; the next layer bridges across that slot beside the window. The
    // board touches the stop face only below the window (z < -openHalfH), which stays flat.
    const layer = toMm(definition.layerHeight);
    inletBox(context, cutId + "windowStep", f, -g.chLo, g.chLo, g.dPcbFront - layer, g.dPcbFront + 0.01, -openHalfH, openHalfH);
    const insDia = toMm(definition.insertDiameter);
    const insDepth = toMm(definition.insertDepth);
    for (var i = 0; i < size(g.bolts); i += 1)
        inletTeardrop(context, cutId + ("bolt" ~ i), f, 0, g.bolts[i], insDia, g.zBase - 1, g.zBase + insDepth, g.zBase,
            INSERT_LEAD_IN_MM);
    inletTeardrop(context, cutId + "clampInsert", f, g.xClampInsert, g.dClamp, insDia, g.zSeat - insDepth, g.zSeat + 1,
        g.zSeat, INSERT_LEAD_IN_MM);
    // Optional zip tie: straight tunnel along x under the floor, open at both side faces (peaked towards -d);
    // above it the walls and rails are cut down to the floor, with a 45 deg ramp in front so the walls print
    // without support.
    if (g.hasTie)
    {
        const xOut0 = -g.noseHalfW - 1;
        const xOut1 = g.shoulderOuter + 1;
        const tieZMid = (g.tieZ0 + g.tieZ1) / 2;
        inletPrismZD(context, cutId + "tieTunnel", f, [[g.tieZ0, g.tieD1], [g.tieZ1, g.tieD1], [g.tieZ1, g.tieD0],
                [tieZMid, g.tieD0 - g.tiePeak], [g.tieZ0, g.tieD0]], xOut0, xOut1);
        const zCutTop = g.zSeat + 1;
        inletPrismZD(context, cutId + "tieGap", f, [[g.zRelief, g.tieD1], [zCutTop, g.tieD1],
                [zCutTop, g.tieD0 - (zCutTop - g.zRelief)], [g.zRelief, g.tieD0]], xOut0, xOut1);
    }
    opBoolean(context, id + "subtract", {
                "targets" : insert,
                "tools" : qCreatedBy(cutId, EntityType.BODY),
                "operationType" : BooleanOperationType.SUBTRACTION
            });

    // Added after the cuts: backstop bumps (stop face towards the board, ramp towards the rear), the sill under
    // the PCB front edge between the receptacle legs (flat, then a 45 deg ramp down), and 45 deg wedges beside the
    // receptacle above the PCB that hold the PCB stop web up to the opening's sides.
    const addId = id + "add";
    const bumpH = toMm(definition.backstopHeight);
    const flatEnd = g.dStop + toMm(definition.backstopLength);
    const bumpProfile = [[g.zPcbBot - 0.1, g.dStop], [g.zPcbBot + bumpH, g.dStop], [g.zPcbBot + bumpH, flatEnd],
            [g.zPcbBot, g.dWallEnd], [g.zPcbBot - 0.1, g.dWallEnd]];
    inletPrismZD(context, addId + "bumpR", f, bumpProfile, g.reliefHalf, g.chLo + 0.01);
    inletPrismZD(context, addId + "bumpL", f, bumpProfile, -g.chLo - 0.01, -g.reliefHalf);
    const sillHalf = toMm(definition.sillWidth) / 2;
    if (sillHalf > 0)
    {
        const sillFlat = g.dPcbFront + toMm(definition.sillLength);
        inletPrismZD(context, addId + "sill", f, [[g.zRelief - 0.01, g.dPcbFront - 0.01], [g.zPcbBot, g.dPcbFront - 0.01],
                [g.zPcbBot, sillFlat], [g.zRelief - 0.01, sillFlat + g.zPcbBot - g.zRelief + 0.01]], -sillHalf, sillHalf);
    }
    const wedge = g.chLo - openHalfW;
    if (wedge > 0)
    {
        for (var side in [-1, 1])
        {
            const wall = side * (g.chLo + 0.01);
            inletPrismXD(context, addId + ("wedge" ~ (side + 1)), f, [[side * openHalfW, g.dPcbFront],
                    [wall, g.dPcbFront], [wall, g.dPcbFront + wedge + 0.01]],
                g.zPcbTop + INLET_COMPONENT_CLEARANCE_MM, g.zNoseRoof + 0.01);
        }
    }
    opBoolean(context, id + "addParts", {
                "tools" : insert,
                "operationType" : BooleanOperationType.UNION
            });
    roundInletEdges(context, id + "round", f, g, insert);
    // The board slides in at the rear end, which is the bed face in print: chamfer the slot walls and rails there.
    var mouth = [];
    for (var side in [-1, 1])
    {
        mouth = append(mouth, qContainsPoint(qOwnedByBody(insert, EntityType.EDGE),
                    inletPoint(f, side * g.chLo, g.dEnd, (g.zPcbBot + g.zSeat) / 2)));
        mouth = append(mouth, qContainsPoint(qOwnedByBody(insert, EntityType.EDGE),
                    inletPoint(f, side * (g.reliefHalf + g.chLo) / 2, g.dEnd, g.zPcbBot)));
    }
    opChamfer(context, id + "mouth", {
                "entities" : qUnion(mouth),
                "chamferType" : ChamferType.EQUAL_OFFSETS,
                "width" : BED_MOUTH_CHAMFER_MM * millimeter
            });
    setProperty(context, { "entities" : insert, "propertyType" : PropertyType.NAME, "value" : "P7a USB-C inlet insert" });
    setProperty(context, { "entities" : insert, "propertyType" : PropertyType.APPEARANCE, "value" : color(0.15, 0.15, 0.17) });
    return insert;
}

/**
 * Rounds P7a's outer edges along d (vertical in print, on its back): the nose corners and the outer corners of the
 * cradle and shoulder. Each edge is found by a point on it; an edge that won't fillet is skipped with a warning.
 */
function roundInletEdges(context is Context, id is Id, f is map, g is map, insert is Query)
{
    const lip = max(0, g.noseHalfH - g.zSeat);
    const taper = g.shoulderOuter - g.wallOuter;
    const dTail0 = g.dShoulderEnd + taper;
    var points = [];
    for (var x in [-g.noseHalfW, g.noseHalfW])
        for (var z in [-g.noseHalfH, g.noseHalfH])
            points = append(points, [x, g.backT / 2, z]);
    points = concatenateArrays([points, [[-g.noseHalfW, (g.backT + g.dEnd) / 2, g.zBase],
                    [-g.noseHalfW, (g.backT + lip + g.dEnd) / 2, g.zSeat],
                    [g.shoulderOuter, (g.backT + g.dShoulderEnd) / 2, g.zBase],
                    [g.shoulderOuter, (g.backT + lip + g.dShoulderEnd) / 2, g.zSeat]]]);
    if (g.dEnd - dTail0 > 4 * PRINT_EDGE_RADIUS_MM)
        points = concatenateArrays([points, [[g.wallOuter, (dTail0 + g.dEnd) / 2, g.zBase], [g.wallOuter, (dTail0 + g.dEnd) / 2, g.zSeat]]]);
    var skipped = 0;
    for (var i = 0; i < size(points); i += 1)
    {
        const edge = qContainsPoint(qOwnedByBody(insert, EntityType.EDGE), inletPoint(f, points[i][0], points[i][1], points[i][2]));
        try silent
        {
            opFillet(context, id + ("edge" ~ i), { "entities" : edge, "radius" : PRINT_EDGE_RADIUS_MM * millimeter });
        }
        catch
        {
            skipped += 1;
        }
    }
    if (skipped > 0)
        reportFeatureWarning(context, id, "P7a: " ~ skipped ~ " of " ~ size(points) ~ " outer edges could not be rounded");
}

/** P7b: strap across the board, screwed to the right shoulder; its feet press the PCB edge margins. */
function buildInletClamp(context is Context, id is Id, definition is map, f is map, g is map) returns Query
{
    const halfW = toMm(definition.clampWidth) / 2;
    const d0 = g.dClamp - halfW;
    const d1 = g.dClamp + halfW;
    const zTop = g.zSeat + toMm(definition.clampThickness);
    const zFoot = g.zPcbTop - toMm(definition.clampPreload);
    const pcbHalf = g.pcbW / 2;
    const partId = id + "part";
    inletBox(context, partId + "strap", f, -pcbHalf, g.shoulderOuter, d0, d1, g.zSeat, zTop);
    inletBox(context, partId + "footL", f, -pcbHalf, -pcbHalf + g.margin, d0, d1, zFoot, g.zSeat + 0.01);
    inletBox(context, partId + "footR", f, pcbHalf - g.margin, pcbHalf, d0, d1, zFoot, g.zSeat + 0.01);
    const strap = qCreatedBy(partId, EntityType.BODY);
    opBoolean(context, id + "union", {
                "tools" : strap,
                "operationType" : BooleanOperationType.UNION
            });
    const clearance = toMm(definition.screwClearance);
    inletRod(context, id + "hole", f, g.xClampInsert, g.dClamp, clearance, g.zSeat - 1, zTop + 1);
    fCone(context, id + "hole" + "leadIn", {
                "topCenter" : inletPoint(f, g.xClampInsert, g.dClamp, zTop + 0.5),
                "topRadius" : (clearance / 2 + SCREW_LEAD_IN_MM + 0.5) * millimeter,
                "bottomCenter" : inletPoint(f, g.xClampInsert, g.dClamp, zTop - SCREW_LEAD_IN_MM),
                "bottomRadius" : clearance / 2 * millimeter
            });
    opBoolean(context, id + "subtract", {
                "targets" : strap,
                "tools" : qCreatedBy(id + "hole", EntityType.BODY),
                "operationType" : BooleanOperationType.SUBTRACTION
            });
    setProperty(context, { "entities" : strap, "propertyType" : PropertyType.NAME, "value" : "P7b inlet clamp" });
    setProperty(context, { "entities" : strap, "propertyType" : PropertyType.APPEARANCE, "value" : color(0.35, 0.35, 0.38) });
    return strap;
}

/** Reference envelopes of the PD trigger board. Returns a map from body name to body query. */
function buildInletBoard(context is Context, id is Id, definition is map, f is map, g is map) returns map
{
    const usbHalfW = toMm(definition.usbWidth) / 2;
    const usbHalfH = toMm(definition.usbHeight) / 2;
    const pcbHalf = g.pcbW / 2;
    const inner = pcbHalf - g.margin;
    const termHalf = toMm(definition.terminalWidth) / 2;
    inletBox(context, id + "pcb", f, -pcbHalf, pcbHalf, g.dPcbFront, g.dPcbRear, g.zPcbBot, g.zPcbTop);
    inletBox(context, id + "usb", f, -usbHalfW, usbHalfW, g.recess, g.dShellRear, -usbHalfH, usbHalfH);
    inletBox(context, id + "top", f, -inner, inner, g.dShellRear, g.dTerminalFront, g.zPcbTop, g.zPcbTop + toMm(definition.topHeight));
    inletBox(context, id + "terminal", f, -termHalf, termHalf, g.dTerminalFront, g.dPcbRear, g.zPcbTop,
        g.zPcbTop + toMm(definition.terminalHeight));
    // Bottom components start behind the sill and its 45 deg ramp (if any).
    const sillEnd = definition.sillWidth > 0 * millimeter ? toMm(definition.sillLength) + g.zPcbBot - g.zRelief : 0;
    inletBox(context, id + "bottom", f, -inner, inner, g.dPcbFront + sillEnd, g.dPcbRear,
        g.zPcbBot - toMm(definition.bottomHeight), g.zPcbBot);
    const names = { "pcb" : "REF PD trigger PCB", "usb" : "REF USB-C receptacle", "top" : "REF DIP switch / top components",
            "terminal" : "REF screw terminal block", "bottom" : "REF bottom components" };
    var bodies = {};
    for (var entry in names)
    {
        const body = qCreatedBy(id + entry.key, EntityType.BODY);
        setProperty(context, { "entities" : body, "propertyType" : PropertyType.NAME, "value" : entry.value });
        setProperty(context, { "entities" : body, "propertyType" : PropertyType.APPEARANCE, "value" : color(0.1, 0.45, 0.2) });
        bodies[entry.value] = body;
    }
    return bodies;
}

/** Warns when `tools` interferes with any of `targets` (a map from name to body query), labelled `label`. */
function warnInletClashes(context is Context, id is Id, label is string, tools is Query, targets is map)
{
    for (var target in targets)
    {
        for (var clash in evCollision(context, { "tools" : tools, "targets" : target.value }))
        {
            const clashType = clash["type"]; // `type` is a keyword: no dot access
            if (clashType == ClashType.INTERFERE || clashType == ClashType.TARGET_IN_TOOL || clashType == ClashType.TOOL_IN_TARGET)
            {
                reportFeatureWarning(context, id, label ~ " collides with " ~ target.key);
                break;
            }
        }
    }
}

function buildUsbcInlet(context is Context, id is Id, definition is map, stage is box)
{
    stage[] = "P7a dimensions";
    const f = { "x0" : toMm(definition.inletX), "y0" : toMm(definition.backY), "z0" : toMm(definition.inletZ) };
    const g = inletGeometry(definition);
    checkInletGeometry(context, id, definition, g);
    stage[] = "P7a insert";
    const insert = buildInletInsert(context, id + "p17", definition, f, g);
    stage[] = "P7b clamp";
    const clamp = buildInletClamp(context, id + "p17b", definition, f, g);
    warnInletClashes(context, id, "P7b inlet clamp", clamp, { "P7a USB-C inlet insert" : insert });
    if (!definition.showBoard)
        return;
    stage[] = "board reference";
    const board = buildInletBoard(context, id + "ref", definition, f, g);
    stage[] = "board clashes";
    warnInletClashes(context, id, "P7a USB-C inlet insert", insert, board);
    // The clamp feet press into the PCB by `clampPreload` on purpose.
    var others = board;
    others["REF PD trigger PCB"] = undefined;
    warnInletClashes(context, id, "P7b inlet clamp", clamp, others);
}

annotation { "Feature Type Name" : "USB-C inlet",
        "Feature Type Description" : "Build B rear USB-C power inlet: P7a cradle for a PD trigger board (nose through U7, bolted to U6) and P7b clamp." }
export const usbcInlet = defineFeature(function(context is Context, id is Id, definition is map)
    precondition
    {
        annotation { "Group Name" : "Placement (shared with the shell: inlet*, cleat gap)", "Collapsed By Default" : false }
        {
            annotation { "Name" : "Receptacle axis X (inletX)" }
            isLength(definition.inletX, { (millimeter) : [0, 435, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Receptacle axis Z (inletZ)" }
            isLength(definition.inletZ, { (millimeter) : [0, 21, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Nose width X (U7 hole = nose + clearance)" }
            isLength(definition.inletNoseWidth, { (millimeter) : [5, 18, 100] } as LengthBoundSpec);
            annotation { "Name" : "Nose height Z (U7 hole = nose + clearance)" }
            isLength(definition.inletNoseHeight, { (millimeter) : [5, 16, 100] } as LengthBoundSpec);
            annotation { "Name" : "U6 bolt 1 Y (at inletX)" }
            isLength(definition.inletBoltY1, { (millimeter) : [0, 132, 1000] } as LengthBoundSpec);
            annotation { "Name" : "U6 bolt 2 Y (at inletX)" }
            isLength(definition.inletBoltY2, { (millimeter) : [0, 122, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Bottom cleat gap, left of inletX" }
            isLength(definition.inletCleatGapLeft, { (millimeter) : [0, 9.5, 100] } as LengthBoundSpec);
            annotation { "Name" : "Bottom cleat gap, right of inletX" }
            isLength(definition.inletCleatGapRight, { (millimeter) : [0, 14.1, 100] } as LengthBoundSpec);
            annotation { "Name" : "U7 outer face Y" }
            isLength(definition.backY, { (millimeter) : [0, 150, 1000] } as LengthBoundSpec);
            annotation { "Name" : "U7 thickness" }
            isLength(definition.backThickness, { (millimeter) : [3, 5.16, 20] } as LengthBoundSpec);
            annotation { "Name" : "U6 top face Z" }
            isLength(definition.floorZ, { (millimeter) : [0, 5.16, 100] } as LengthBoundSpec);
            annotation { "Name" : "Bottom back cleat top Z" }
            isLength(definition.cleatTopZ, { (millimeter) : [0, 17.16, 100] } as LengthBoundSpec);
            annotation { "Name" : "Bottom back cleat depth (Y)" }
            isLength(definition.cleatDepth, { (millimeter) : [0, 12, 100] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "PD trigger board (measure on arrival)", "Collapsed By Default" : false }
        {
            annotation { "Name" : "PCB length (along Y)" }
            isLength(definition.pcbLength, { (millimeter) : [10, 25, 60] } as LengthBoundSpec);
            annotation { "Name" : "PCB width (X)" }
            isLength(definition.pcbWidth, { (millimeter) : [9.5, 11, 30] } as LengthBoundSpec);
            annotation { "Name" : "PCB thickness" }
            isLength(definition.pcbThickness, { (millimeter) : [0.6, 1.6, 3] } as LengthBoundSpec);
            annotation { "Name" : "Component-free PCB edge strip (rail and clamp foot width)" }
            isLength(definition.pcbMargin, { (millimeter) : [0.5, 1, 3] } as LengthBoundSpec);
            annotation { "Name" : "Receptacle shell width" }
            isLength(definition.usbWidth, { (millimeter) : [8, 8.94, 12] } as LengthBoundSpec);
            annotation { "Name" : "Receptacle shell height" }
            isLength(definition.usbHeight, { (millimeter) : [2.5, 3.26, 6] } as LengthBoundSpec);
            annotation { "Name" : "Receptacle shell length" }
            isLength(definition.usbLength, { (millimeter) : [3, 7.35, 15] } as LengthBoundSpec);
            annotation { "Name" : "Receptacle mouth ahead of the PCB front edge" }
            isLength(definition.usbOverhang, { (millimeter) : [0, 0.5, 5] } as LengthBoundSpec);
            annotation { "Name" : "Receptacle axis above the PCB top face (top-mount = shell height / 2)" }
            isLength(definition.usbAxisAbovePcb, { (millimeter) : [-2, 1.63, 5] } as LengthBoundSpec);
            annotation { "Name" : "Top components height (DIP switch)" }
            isLength(definition.topHeight, { (millimeter) : [1, 7, 15] } as LengthBoundSpec);
            annotation { "Name" : "Bottom components height (incl. trimmed leads)" }
            isLength(definition.bottomHeight, { (millimeter) : [0, 2, 5] } as LengthBoundSpec);
            annotation { "Name" : "Screw terminal block width (X)" }
            isLength(definition.terminalWidth, { (millimeter) : [5, 11, 20] } as LengthBoundSpec);
            annotation { "Name" : "Screw terminal block depth (Y, at the PCB rear end)" }
            isLength(definition.terminalDepth, { (millimeter) : [3, 7.5, 15] } as LengthBoundSpec);
            annotation { "Name" : "Screw terminal block height" }
            isLength(definition.terminalHeight, { (millimeter) : [3, 10, 20] } as LengthBoundSpec);
            annotation { "Name" : "Show board reference bodies", "Default" : true }
            definition.showBoard is boolean;
        }
        annotation { "Group Name" : "Face (receptacle side)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Receptacle mouth recess behind the face" }
            isLength(definition.recess, { (millimeter) : [0, 1, 5] } as LengthBoundSpec);
            annotation { "Name" : "Overmold counterbore width (depth = recess)" }
            isLength(definition.overmoldWidth, { (millimeter) : [9, 13, 30] } as LengthBoundSpec);
            annotation { "Name" : "Overmold counterbore height" }
            isLength(definition.overmoldHeight, { (millimeter) : [3, 7.5, 20] } as LengthBoundSpec);
            annotation { "Name" : "Face chamfer (45 deg)" }
            isLength(definition.faceChamfer, { (millimeter) : [0, 0.5, 3] } as LengthBoundSpec);
            annotation { "Name" : "Receptacle opening clearance (per side)" }
            isLength(definition.usbClearance, { (millimeter) : [0, 0.15, 1] } as LengthBoundSpec);
            annotation { "Name" : "Sill under the PCB front edge: flat length before its 45 deg ramp" }
            isLength(definition.sillLength, { (millimeter) : [0, 1, 5] } as LengthBoundSpec);
            annotation { "Name" : "Sill width, between the receptacle legs (0 = no sill)" }
            isLength(definition.sillWidth, { (millimeter) : [0, 7, 11] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "Cradle and clamp", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Board fit in the channel (per side)" }
            isLength(definition.boardFit, { (millimeter) : [0, 0.2, 1] } as LengthBoundSpec);
            annotation { "Name" : "Channel wall thickness" }
            isLength(definition.wallThickness, { (millimeter) : [1.2, 2.4, 6] } as LengthBoundSpec);
            annotation { "Name" : "Rails start behind the PCB front edge (clear of the receptacle legs)" }
            isLength(definition.railStart, { (millimeter) : [0, 7, 30] } as LengthBoundSpec);
            annotation { "Name" : "Backstop bump height (above the rails)" }
            isLength(definition.backstopHeight, { (millimeter) : [0.4, 1.2, 3] } as LengthBoundSpec);
            annotation { "Name" : "Backstop bump flat length" }
            isLength(definition.backstopLength, { (millimeter) : [0.5, 1.5, 5] } as LengthBoundSpec);
            annotation { "Name" : "Backstop bump ramp length" }
            isLength(definition.backstopRamp, { (millimeter) : [0.5, 3, 10] } as LengthBoundSpec);
            annotation { "Name" : "Clamp centre behind the PCB front edge" }
            isLength(definition.clampOffset, { (millimeter) : [3, 12, 50] } as LengthBoundSpec);
            annotation { "Name" : "Clamp width (Y)" }
            isLength(definition.clampWidth, { (millimeter) : [4, 8, 20] } as LengthBoundSpec);
            annotation { "Name" : "Clamp thickness" }
            isLength(definition.clampThickness, { (millimeter) : [1.6, 3, 8] } as LengthBoundSpec);
            annotation { "Name" : "Clamp feet preload into the PCB" }
            isLength(definition.clampPreload, { (millimeter) : [0, 0.2, 1] } as LengthBoundSpec);
            annotation { "Name" : "M3 heat-set insert hole diameter" }
            isLength(definition.insertDiameter, { (millimeter) : [3, 4.7, 6] } as LengthBoundSpec);
            annotation { "Name" : "M3 heat-set insert hole depth" }
            isLength(definition.insertDepth, { (millimeter) : [3, 6, 10] } as LengthBoundSpec);
            annotation { "Name" : "M3 clearance hole (clamp)" }
            isLength(definition.screwClearance, { (millimeter) : [3, 3.4, 4] } as LengthBoundSpec);
            annotation { "Name" : "Print layer height (P7a on its back: stepped bridge over the window)" }
            isLength(definition.layerHeight, { (millimeter) : [0.05, 0.2, 0.4] } as LengthBoundSpec);
            annotation { "Name" : "Body length behind the backstop bumps (rear U6 insert wall)" }
            isLength(definition.tailLength, { (millimeter) : [0, 0.9, 40] } as LengthBoundSpec);
            annotation { "Name" : "Zip tie tunnel width (Y; tunnel along X under the floor; 0 = none)" }
            isLength(definition.tieWidth, { (millimeter) : [0, 0, 10] } as LengthBoundSpec);
            annotation { "Name" : "Zip tie tunnel height (Z, below its 45 deg peak)" }
            isLength(definition.tieHeight, { (millimeter) : [1, 2, 5] } as LengthBoundSpec);
        }
    }
    {
        var stage = new box("start");
        try
        {
            buildUsbcInlet(context, id, definition, stage);
        }
        catch (e)
        {
            throw regenError("USB-C inlet failed at step '" ~ stage[] ~ "': " ~ toString(e));
        }
    });
