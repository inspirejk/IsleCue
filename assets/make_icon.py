"""Build a Windows multi-resolution ICO from the #3 vector mark.
Pillow is a development-only dependency. Each size has optical adjustment;
Windows does not need Python, a separate icon file, or any rasterizer.
"""
import io
import struct
from pathlib import Path
from PIL import Image, ImageDraw

SIZES = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)
ROOT = Path(__file__).resolve().parent
GREEN = "#00ed72"
DOT = "#00e600"
BLACK = "#070809"

def render(n):
    aa = 12
    im = Image.new("RGBA", (n*aa, n*aa))
    d = ImageDraw.Draw(im)
    u = n*aa / 256
    def box(coords):
        return tuple(round(v*u) for v in coords)
    def rounded(coords, radius, fill):
        d.rounded_rectangle(box(coords), radius=round(radius*u), fill=fill)

    # Use a wider stroke and slightly taller shape at tray sizes to preserve
    # the recognizable pill, dot, and two lines on dark and light taskbars.
    if n <= 40:
        outer = (5, 64, 251, 192)
        border = max(256/n*1.0, 6.0)
        dot_r = 24 if n <= 24 else 21
        dot_x = 71
        bars = ((117, 96, 207, 113), (117, 142, 190, 159))
    else:
        outer = (9.5, 76.5, 246.5, 179.5)
        border = max(256/n*.85, 5.0)
        dot_r, dot_x = 17.5, 71
        bars = ((114, 109, 206, 121), (114, 134, 189, 146))
    x0,y0,x1,y1 = outer
    rounded(outer, (y1-y0)/2, GREEN)
    inside = (x0+border, y0+border, x1-border, y1-border)
    rounded(inside, (inside[3]-inside[1])/2, BLACK)
    d.ellipse(box((dot_x-dot_r,128-dot_r,dot_x+dot_r,128+dot_r)), fill=DOT)
    for xy in bars:
        rounded(xy, (xy[3]-xy[1])/2, "#ffffff")
    return im.resize((n,n), Image.Resampling.LANCZOS)

def bitmap(im):
    # 32-bit BGRA + AND mask for classic small icon resources.
    n = im.width
    flipped = im.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    stride = ((n+31)//32)*4
    mask = bytearray(stride*n)
    alpha = flipped.getchannel("A")
    for y in range(n):
        for x in range(n):
            if alpha.getpixel((x,y)) == 0:
                mask[y*stride + x//8] |= 1 << (7-x%8)
    header = struct.pack("<IiiHHIIiiII",40,n,n*2,1,32,0,n*n*4+len(mask),0,0,0,0)
    return header + flipped.tobytes("raw","BGRA") + mask

def build():
    out = bytearray(struct.pack("<HHH",0,1,len(SIZES)))
    images = []
    offset = 6 + 16*len(SIZES)
    for n in SIZES:
        im = render(n)
        if n >= 64:
            b = io.BytesIO(); im.save(b,format="PNG",optimize=True); raw = b.getvalue()
        else:
            raw = bitmap(im)
        dim = n if n < 256 else 0
        out.extend(struct.pack("<BBBBHHII",dim,dim,0,0,1,32,len(raw),offset))
        images.append(raw); offset += len(raw)
    for image in images:
        out.extend(image)
    (ROOT/"IsleCue.ico").write_bytes(out)

if __name__ == "__main__":
    build()
