"""Draws his handwriting and saves it as a font.

    python assets/hand.py site/fonts/blot-hand.woff2

Needs fonttools, brotli and shapely. A letter is a width and the strokes of the pen,
as points on a line that starts at 0. Small letters are 48 high and capitals 77. An
exclamation mark after a point is a sharp corner, everything else is smooth.
"""
import math
import random
import sys

from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from shapely.geometry import MultiPoint, Point
from shapely.ops import unary_union

BIG, PEN, WAYS = 10.4, 3.7, 3
DOT = '{0},{1} {0}.6,{1}.5'

LETTERS = {
    'a': (45, '35,40 24,48 11,41 6,23 12,5 23,2 32,12 36,30 | 37,47 36,20 38,6 43,2'),
    'b': (45, '8,78 8,40 8,3 | 8,28 16,43 28,46 38,34 37,14 26,2 14,3 8,12'),
    'c': (40, '36,38 27,47 14,44 6,28 9,10 20,1 35,8'),
    'd': (47, '36,38 25,47 12,42 6,24 12,5 23,1 33,11 37,28 | 38,78 37,30 38,8 42,2'),
    'e': (42, '7,25 22,27 36,30 34,42 23,48 11,41 6,24 11,6 23,0 37,8'),
    'f': (32, '34,70 27,78 18,74 15,58 15,20 14,0 | 4,44 16,45 30,46'),
    'g': (45, '35,40 24,48 11,41 6,24 12,6 23,3 32,13 36,30 | 37,47 37,10 34,-16 22,-26 8,-20'),
    'h': (45, '8,78 8,40 8,0 | 8,26 17,42 28,46 35,36 36,16 37,0'),
    'i': (19, '9,46 9,22 10,1 | ' + DOT.format(9, 63)),
    'j': (25, '16,46 16,4 13,-18 2,-24 | ' + DOT.format(16, 63)),
    'k': (40, '8,78 8,40 8,0 | 34,45 20,30 9,22 | 14,26 24,14 37,0'),
    'l': (21, '9,78 9,30 11,6 17,1'),
    'm': (62, '7,46 8,20 8,0 | 8,28 16,43 25,45 30,32 30,0 | 30,28 38,43 48,45 53,32 54,0'),
    'n': (45, '7,46 8,20 8,0 | 8,27 17,43 28,46 35,35 36,14 37,0'),
    'o': (44, '20,47 8,40 5,23 11,5 23,1 36,9 39,27 33,42 19,48'),
    'p': (45, '8,46 8,10 8,-27 | 8,30 17,44 29,46 38,33 36,13 25,2 14,4 8,14'),
    'q': (47, '35,40 24,48 11,41 6,24 12,6 23,3 32,13 36,30 | 37,47 37,5 37,-26 45,-20'),
    'r': (32, '8,46 9,20 9,0 | 9,26 17,41 30,45'),
    's': (37, '32,40 22,48 10,42 12,30 26,22 32,11 22,0 6,6'),
    't': (34, '16,68 16,30 19,6 31,3 | 4,46 17,47 32,48'),
    'u': (45, '8,46 8,20 14,3 25,3 34,16 | 36,46 36,18 38,2'),
    'v': (39, '5,46 12,22 19,1! 26,22 34,47'),
    'w': (59, '5,46 11,22 17,1! 24,20 29,38! 35,18 41,1! 48,24 54,47'),
    'x': (40, '6,46 20,23 36,0 | 35,47 20,23 5,0'),
    'y': (40, '6,46 12,26 20,10 | 36,47 26,16 16,-12 5,-26'),
    'z': (41, '6,45 20,45 35,45! 20,22 6,2! 20,2 37,3'),
    'A': (55, '4,0 16,40 28,77! 40,40 51,0 | 12,27 28,28 45,28'),
    'B': (52, '9,76 9,38 9,0 | 9,75 28,76 40,64 32,46 10,41! 34,40 46,22 34,3 9,1'),
    'C': (54, '48,64 36,76 20,72 7,50 8,24 22,4 38,2 51,14'),
    'D': (56, '9,76 9,38 9,0 | 8,75 30,73 49,52 48,24 31,4 8,1'),
    'E': (48, '42,75 24,76 9,75! 9,38 9,1! 26,1 44,2 | 9,40 24,41 38,41'),
    'F': (45, '43,75 24,76 9,75! 9,38 9,0 | 9,40 24,41 37,41'),
    'G': (57, '49,64 37,76 20,72 7,50 8,24 21,4 38,2 50,14 51,34! 42,34 33,34'),
    'H': (57, '9,77 9,38 9,0 | 48,77 48,38 49,0 | 9,39 28,40 48,40'),
    'I': (29, '4,76 14,76 24,76 | 14,76 14,38 14,1 | 3,1 14,1 25,1'),
    'J': (40, '32,77 32,30 28,8 16,1 5,12'),
    'K': (50, '9,77 9,38 9,0 | 45,76 27,54 10,36 | 20,45 33,22 48,0'),
    'L': (45, '9,77 9,38 9,1! 26,1 43,2'),
    'M': (66, '7,0 9,40 13,77! 23,50 33,24! 43,50 54,77! 57,40 60,0'),
    'N': (56, '9,0 9,40 10,77! 28,40 47,1! 48,40 48,77'),
    'O': (59, '27,77 12,68 5,40 12,10 29,0 48,12 54,40 46,68 26,78'),
    'P': (48, '9,77 9,38 9,0 | 9,75 30,76 44,62 36,42 10,36'),
    'Q': (61, '27,77 12,68 5,40 12,10 29,0 48,12 54,40 46,68 26,78 | 34,20 45,6 58,-6'),
    'R': (51, '9,77 9,38 9,0 | 9,75 30,76 44,62 36,42 10,36 | 24,38 36,20 48,0'),
    'S': (49, '44,66 32,77 14,72 10,56 28,42 44,28 42,8 24,0 6,10'),
    'T': (51, '3,75 26,76 50,77 | 27,76 26,38 27,0'),
    'U': (56, '9,77 9,40 11,14 25,1 41,8 48,30 48,77'),
    'V': (53, '4,77 16,38 27,1! 38,38 50,77'),
    'W': (73, '4,77 12,38 20,1! 29,30 36,56! 44,30 53,1! 62,38 70,77'),
    'X': (52, '6,77 27,39 48,0 | 47,77 27,39 5,0'),
    'Y': (52, '5,77 16,56 27,40 | 48,77 37,58 27,40! 27,20 26,0'),
    'Z': (53, '6,75 28,76 47,76! 26,38 6,2! 28,1 49,2'),
    '0': (49, '24,75 10,64 5,38 11,9 25,0 40,10 45,38 39,64 23,76'),
    '1': (31, '6,60 16,68 22,75! 22,38 22,0'),
    '2': (48, '7,60 16,74 32,73 39,58 28,34 7,2! 24,2 43,3'),
    '3': (47, '8,66 22,76 36,68 34,50 19,41! 36,37 43,20 30,2 7,8'),
    '4': (49, '32,0 32,38 32,75! 18,48 4,24! 24,23 45,24'),
    '5': (47, '41,74 26,74 12,74! 11,58 10,44! 26,48 41,36 39,12 23,0 6,8'),
    '6': (46, '36,72 18,58 8,34 10,10 24,0 39,10 40,28 28,41 12,32'),
    '7': (44, '6,74 24,74 42,75! 28,40 17,0'),
    '8': (49, '24,40 10,54 14,70 27,76 39,66 36,52 24,40 9,24 12,6 26,0 41,8 41,26 25,40'),
    '9': (46, '38,56 27,42 12,44 7,60 16,74 31,74 39,58 37,30 28,0'),
    '.': (17, DOT.format(8, 2)),
    ',': (17, '9,4 8,-4 3,-12'),
    ':': (17, DOT.format(8, 2) + ' | ' + DOT.format(8, 36)),
    ';': (17, '9,4 8,-4 3,-12 | ' + DOT.format(9, 36)),
    '!': (19, '9,77 9,45 9,24 | ' + DOT.format(9, 2)),
    '?': (42, '6,60 14,75 30,74 37,58 26,44 20,34 20,24 | ' + DOT.format(20, 2)),
    "'": (15, '8,78 7,70 7,62'),
    '’': (16, '10,78 9,69 5,61'),
    '‘': (16, '9,78 6,70 8,61'),
    '"': (26, '8,78 7,70 7,62 | 19,78 18,70 18,62'),
    '“': (27, '9,78 6,70 8,61 | 20,78 17,70 19,61'),
    '”': (27, '10,78 9,69 5,61 | 21,78 20,69 16,61'),
    '-': (36, '6,28 18,28 30,29'),
    '…': (47, ' | '.join(DOT.format(x, 2) for x in (8, 23, 38))),
    '(': (25, '20,84 9,60 8,20 19,-10'),
    ')': (25, '5,84 16,60 17,20 6,-10'),
    '/': (41, '5,-6 20,36 36,82'),
    '+': (44, '6,36 22,36 38,37 | 22,54 22,36 22,18'),
    '&': (51, '47,4 28,34 15,58 22,75 34,68 28,48 8,22 14,4 30,4 46,30'),
    '%': (51, '42,74 24,38 8,0 | 13,74 5,64 12,54 20,63 12,75 | 38,20 30,10 38,0 46,10 37,21'),
    '#': (50, '20,70 16,38 12,6 | 37,70 33,38 29,6 | 6,49 26,50 46,51 | 3,26 23,27 43,28'),
    'é': (42, '7,25 22,27 36,30 34,42 23,48 11,41 6,24 11,6 23,0 37,8 | 20,60 25,67 30,73'),
}


def curve(points):
    """Every point is passed, and the way between them is round."""
    if len(points) == 2:
        return points
    p = [points[0], *points, points[-1]]
    line = []
    for a, b, c, d in zip(p, p[1:], p[2:], p[3:]):
        for n in range(8):
            t = n / 8
            line.append(tuple(.5 * (2 * b[i] + (c[i] - a[i]) * t + (2 * a[i] - 5 * b[i] + 4 * c[i] - d[i]) * t * t
                                    + (3 * b[i] - a[i] - 3 * c[i] + d[i]) * t ** 3) for i in (0, 1)))
    return line + [points[-1]]


def ink(strokes, luck):
    """A pen that is pressed a little harder in the middle of a stroke."""
    lean, blobs = luck.gauss(0, .018), []
    for stroke in strokes.split(' | '):
        parts = [[]]
        for word in stroke.split():
            x, y = (float(v) + luck.gauss(0, .75) for v in word.rstrip('!').split(','))
            parts[-1].append((x + y * lean, y))
            if word.endswith('!'):
                parts.append([parts[-1][-1]])
        line = [p for part in parts for p in curve(part)]
        dots = [Point(p).buffer(PEN * (.9 + .16 * math.sin(math.pi * i / max(1, len(line) - 1))), 6) for i, p in enumerate(line)]
        blobs += [MultiPoint([*a.exterior.coords, *b.exterior.coords]).convex_hull for a, b in zip(dots, dots[1:])]
    return unary_union(blobs).simplify(.12)


def outline(shape):
    pen = TTGlyphPen(None)
    for part in getattr(shape, 'geoms', [shape]):
        for ring, clockwise in [(part.exterior, True), *((hole, False) for hole in part.interiors)]:
            points = [(round(x * BIG), round(y * BIG)) for x, y in ring.coords[:-1]]
            if ring.is_ccw == clockwise:
                points.reverse()
            pen.moveTo(points[0])
            for p in points[1:]:
                pen.lineTo(p)
            pen.closePath()
    return pen.glyph()


def main(to):
    luck, glyphs, wide, names = random.Random(9), {}, {}, {}
    empty = TTGlyphPen(None).glyph()
    for name, w in (('.notdef', 30), ('space', 21)):
        glyphs[name], wide[name] = empty, (round(w * BIG), 0)
    for letter, (w, strokes) in LETTERS.items():
        for way in range(WAYS):
            name = f'u{ord(letter):04X}' + (f'.{way}' if way else '')
            glyphs[name], wide[name] = outline(ink(strokes, luck)), (round(w * BIG), 0)
        names[ord(letter)] = f'u{ord(letter):04X}'
    font = FontBuilder(1000, isTTF=True)
    font.setupGlyphOrder(list(glyphs))
    font.setupCharacterMap({32: 'space', 160: 'space', 8211: names[45], 8212: names[45], **names})
    font.setupGlyf(glyphs)
    font.setupHorizontalMetrics({n: (w, glyphs[n].xMin if glyphs[n].numberOfContours else 0) for n, (w, _) in wide.items()})
    font.setupHorizontalHeader(ascent=900, descent=-320)
    font.setupNameTable({'familyName': 'Blot Hand', 'styleName': 'Regular', 'copyright': 'Drawn for Blot. MIT licence.'})
    font.setupOS2(sTypoAscender=900, sTypoDescender=-320, usWinAscent=950, usWinDescent=340, sxHeight=500, sCapHeight=800)
    font.setupPost()
    # The same letter comes out a little different each time.
    first = ' '.join(names.values())
    ways = [f'@w{way} = [{" ".join(n + (f".{way}" if way else "") for n in names.values())}];' for way in range(WAYS)]
    addOpenTypeFeaturesFromString(font.font, '\n'.join(ways) + "\nfeature calt { sub @w0 @w0' by @w1; sub @w1 @w0' by @w2; } calt;")
    font.font.flavor = 'woff2'
    font.save(to)


main(sys.argv[1])
