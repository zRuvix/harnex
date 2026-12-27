# Makes the two fonts of the installer from the one of the app: python fonts.py (needs fonttools and brotli)
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
here = Path(__file__).parent
source = here / '../../../frontend/node_modules/@fontsource-variable/onest/files/onest-latin-wght-normal.woff2'
for weight, name in [(400, 'Harnex Text'), (700, 'Harnex Bold')]:
    font = instancer.instantiateVariableFont(TTFont(source), {'wght': weight})
    font.flavor = None
    for record in font['name'].names:
        said = {1: name, 2: 'Regular', 3: f'{name} 1', 4: name, 6: name.replace(' ', ''), 16: name, 17: 'Regular'}.get(record.nameID)
        if said: record.string = said
    # Windows takes the height of a line from the font, and that of a headline is less.
    em, os2 = font['head'].unitsPerEm, font['OS/2']
    os2.usWinAscent, os2.usWinDescent = round(em * .94), round(em * .25)
    os2.sTypoAscender, os2.sTypoDescender, os2.sTypoLineGap = os2.usWinAscent, -os2.usWinDescent, 0
    font['hhea'].ascent, font['hhea'].descent, font['hhea'].lineGap = os2.usWinAscent, -os2.usWinDescent, 0
    os2.usWeightClass, os2.fsSelection, font['head'].macStyle = 400, 0x40, 0
    font.save(here / f"{name.replace(' ', '')}.ttf")
