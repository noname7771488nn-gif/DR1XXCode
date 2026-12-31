"""Render the DR1XXCode artwork with Python, numpy and Pillow (no network)."""
from io import BytesIO
from io import BytesIO
from math import sin
from pathlib import Path
import random
import struct

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont


ASSETS = Path(__file__).resolve().parents[1] / 'assets'
AA = Image.Resampling.LANCZOS


def image(rgb):
    return Image.fromarray(np.clip(rgb, 0, 255).astype('uint8'))


def curve(a, b, c, d):
    return [tuple((1-t)**3 * a[i] + 3*(1-t)**2*t * b[i] + 3*(1-t)*t*t * c[i] + t**3 * d[i]
                  for i in range(2)) for t in (j/80 for j in range(81))]


def symbol(n, small=False, dark=False, flat=False):
    """The slash and open bowl are two continuous silhouettes at every size."""
    y, x = np.ogrid[:n, :n]
    u, v = x / n, y / n
    res = Image.new('RGBA', (n, n))
    bowl = (curve((625, 236), (817, 236), (918, 349), (849, 551)) +
            curve((849, 551), (796, 709), (668, 788), (472, 788)) +
            [(383, 788), (433, 636)] +
            curve((495, 636), (593, 636), (653, 601), (685, 507)) +
            curve((685, 507), (714, 419), (680, 388), (591, 388)) +
            [(515, 388), (565, 236)])
    slash = [(153, 788), (335, 236), (494, 236), (312, 788)]
    for left, points in [(False, bowl), (True, slash)]:
        mask = Image.new('L', (n, n))
        if small:
            points = [(a + (-12 if left else 12), b) for a, b in points]
        ImageDraw.Draw(mask).polygon([(round(a*n/1024), round(b*n/1024)) for a, b in points], 255)
        if flat:
            color = (18, 42, 51) if left else (4, 126, 117)
            if not dark:
                color = (246, 251, 251) if left else (112, 231, 204)
            layer = Image.new('RGB', (n,n), color)
        else:
            t = np.clip((v - 0.22) * 1.65 + (u - 0.5) * 0.30, 0, 1)
            colors = [(255,255,250), (231,246,250), (172,208,225)] if left else [
                (179,255,220), (99,237,204), (28,165,177)]
            layer = image(np.stack([np.interp(t, [0, 0.54, 1], ch) for ch in zip(*colors)], axis=2))
        layer.putalpha(mask)
        res.alpha_composite(layer)
    return res


def tile(n, small=False):
    y, x = np.ogrid[:n,:n]
    x, y = (x+0.5)/n, (y+0.5)/n
    radius = (abs(2*x-1)**4.35 + abs(2*y-1)**4.35)**(1/4.35)
    edge = 0.93 - radius
    light = 0.7*(1-y) + 0.3*(1-x)
    color = np.array([9,15,26]) + (light**1.65)[...,None]*[21,31,32]
    halo = np.exp(-((x-.84)**2+(y-.2)**2)/.085)
    color += halo[...,None]*[0,22,18]
    if not small:
        rim = np.exp(-((edge-.004)/.008)**2)*(0.4+0.6*light)
        color += rim[...,None]*[65,82,80]
        color += np.exp(-((edge-.014)/.032)**2)[...,None]*[4,6,8]
    res = image(color).convert('RGBA')
    res.putalpha(Image.fromarray(np.clip((edge*n/2+.5)*255,0,255).astype('uint8')))
    mark = symbol(n,small=small)
    if not small:
        shadow = Image.new('RGBA',(n,n))
        shadow.putalpha(mark.getchannel('A').filter(ImageFilter.GaussianBlur(n*.014)).point(lambda a:a*.46))
        res.alpha_composite(shadow,(0,round(n*.011)))
    res.alpha_composite(mark)
    return res


def icns_bytes(frame):
    """Write modern and legacy ICNS chunks (including 16/32 px) as PNG data."""
    parts = []
    for kind, size in [('icp4', 16), ('icp5', 32), ('icp6', 64), ('ic07', 128), ('ic08', 256),
                       ('ic09', 512), ('ic10', 1024), ('ic11', 32), ('ic12', 64), ('ic13', 256), ('ic14', 512)]:
        buf = BytesIO()
        frame(size).save(buf, 'PNG', optimize=True)
        parts.append((kind.encode(), buf.getvalue()))
    body = b'TOC ' + struct.pack('>I', 8 + 8 * len(parts)) + b''.join(
        kind + struct.pack('>I', 8 + len(data)) for kind, data in parts)
    body += b''.join(kind + struct.pack('>I', 8 + len(data)) + data for kind, data in parts)
    return b'icns' + struct.pack('>I', 8 + len(body)) + body


def icons():
    large, small = tile(1536), tile(512, small=True)
    def frame(size):
        return (small if size <= 24 else large).resize((size,size),AA)
    (ASSETS/'DR1XXCode.icns').write_bytes(icns_bytes(frame))
    frame(512).save(ASSETS/'DR1XXCode.png', optimize=True)
    sizes = [16,20,24,32,40,48,64,96,128,256]
    frame(256).save(ASSETS/'DR1XXCode.ico', format='ICO', sizes=[(s,s) for s in sizes],
                    append_images=[frame(s) for s in sizes[:-1]])
    for dark, name in [(False,'mark'), (True,'mark-ink')]:
        symbol(768, flat=True,dark=dark).resize((128,128),AA).save(ASSETS/(name+'.png'))


def palette(t, stops):
    positions, colors = zip(*stops)
    return np.stack([np.interp(t,positions,chan) for chan in zip(*colors)],axis=2).astype('float32')


def landscape():
    # Draw in 1600 x 500 design coordinates, at double resolution.
    rng=random.Random(1713)
    noise=np.random.default_rng(1713)
    W,H=3200,1000
    v,u=np.ogrid[:H,:W]
    x,y=u.astype('float32')/2,v.astype('float32')/2
    sky=palette(y,[(0,(7,17,33)),(173,(16,43,60)),(255,(41,86,102)),
                   (339,(141,184,183)),(385,(253,201,149)),(500,(30,64,74))])
    sky=np.repeat(sky,W,axis=1)
    # Curtains of light, fine enough to still read as one shape in the installer.
    for band in range(3):
        z=(x + (y-118)*.29 - 845 + band*94)/700
        foot=136 + 87*np.sin(z*4.7-.28) + 24*np.sin(z*11.4+.6) + 24*band
        dist=foot-y
        strength=np.exp(-((z-.55)/.55)**2)
        vertical=np.exp(-np.abs(dist)/np.where(dist>0, 68-band*10, 13))
        vertical*=0.76+.24*np.sin(z*19+band*4)
        rays=1.
        for spacing,amp in [(152,.15),(420,.065),(1100,.045)]:
            grid=np.linspace(-2,2,spacing*4)
            rays=rays+amp*np.interp(z,grid,noise.normal(0,1,len(grid)))
        power=(strength*vertical*rays*(1,0.46,0.26)[band]).astype('float32')
        sky+=power[...,None]*[(28,126,86),(8,79,94),(34,63,104)][band]
    sky+=np.exp(-((x-1265)**2+(y-128)**2)/3350)[...,None]*[28,28,18]
    img=image(sky)
    del sky,rays,dist,power,z
    def pt(a,b):return round(a*2),round(b*2)
    def poly(points,color): d.polygon([pt(a,b) for a,b in points], fill=color)
    def line(points,color,w=1): d.line([pt(a,b) for a,b in points],fill=color,width=max(1,round(2*w)))
    def dot(a,b,r,color): d.ellipse([pt(a-r,b-r),pt(a+r,b+r)],fill=color)
    d=ImageDraw.Draw(img,'RGBA')
    for i in range(570):
        a,b=rng.uniform(15,1585),rng.uniform(6,300)
        r=.35+1.15*rng.random()**6
        dot(a,b,r,(222,247,255,rng.randint(46,182)))
        if i%86==0:
            for dx,dy in [(0,4),(2.7,0)]:line([(a-dx,b-dy),(a+dx,b+dy)],(255,247,222,159),.6)
    # A crescent cut out of the actual sky keeps light continuous on its dark side.
    moon=Image.new('L',img.size);m=ImageDraw.Draw(moon)
    m.ellipse([pt(1236,99),pt(1294,157)],fill=255)
    m.ellipse([pt(1249,88),pt(1305,144)],fill=0)
    img.paste((255,240,197),mask=moon)
    for j in range(70):
        line([(1008+j*1.4,103-j*.5),(1008+(j+1)*1.4,103-(j+1)*.5)],(221,252,235,round(210*(1-j/70)**2)),1.)
    dot(1008,103,1.25,'#ecfff6')
    # Broken alpine silhouettes, with branching snow fields on the lit faces.
    def terrain(anchors,rough=1.):
        xs,ys=zip(*anchors)
        points=np.arange(W)/2
        ridge=np.interp(points,xs,ys)
        for freq,amp in [(32,5),(14,3),(6,1.5),(2,.9),(.8,.45)]:
            grid=np.arange(0,1601+freq,freq)
            ridge+=np.interp(points,grid,noise.normal(0,rough*amp,len(grid)))
        return ridge
    def ridge(coords,col):
        poly([(0,500)]+[(i*.5,b) for i,b in enumerate(coords)]+[(1600,500)],col)
    far=terrain([(0,248),(635,271),(740,211),(810,286),(901,253),(995,303),(1125,208),(1177,250),
                 (1229,225),(1313,311),(1401,248),(1441,260),(1600,196)],.84)
    ridge(far,'#557e8b')
    for a,b,w in [(1125,208,104),(1229,225,60),(740,211,60)]:
        start=round(2*a)
        for j in range(0,w,3):
            t=start+j*2
            run=rng.uniform(8,58)*(1-j/w)**.55
            poly([(t/2,far[t]),(t/2+4,far[t+6]),(t/2+run*.28,far[t]+run)],(169,212,215,90))
    mid=terrain([(0,256),(570,312),(800,245),(842,256),(926,174),(961,216),(978,207),
                 (1011,251),(1039,245),(1140,319),(1295,337),(1420,239),(1496,211),(1600,225)],.75)
    ridge(mid,'#2e5468')
    for a,b,w,sign in [(926,174,89,1),(978,207,65,1),(1039,245,75,1),(1496,211,130,-1)]:
        start=round(2*a)
        yy=mid[start]
        poly([(a,yy),(a+sign*w,yy+85),(a+sign*42,yy+86),(a+sign*6,yy+55)],'#547989')
        for j in range(0,w,2):
            t=start+sign*j*2
            run=(rng.uniform(7,26)+24*(.5+.5*sin(j*.23)))*(1-j/w)**.65
            k=run*(.24+.26*rng.random())
            poly([(t/2,mid[t]),(t/2+sign*5,mid[t+sign*10]),(t/2+sign*k,mid[t]+run)],(156,206,210,118))
            if rng.random()>.45:
                poly([(t/2,mid[t]),(t/2-sign*3,mid[t-sign*6]),(t/2-sign*k,mid[t]+run*.65)],(117,171,187,110))
    # Atmospheric perspective towards the water.
    haze=np.exp(-((y-345)/54)**2)*np.exp(-((x-1140)/595)**2)
    img.paste((113,169,179),mask=Image.fromarray((haze*176).astype('uint8')))
    def pine(a,b,h,col,lit=False):
        lean=rng.uniform(-.035,.035)
        line([(a,b),(a+lean*h,b-h)],col,max(.5,h*.017))
        levels=round(6+h*.075)
        for j in range(levels):
            f=(j+.3)/levels
            cy=b-h+h*f*.94
            cx=a+lean*h*(1-f)
            w=h*(.019+f*.144)*rng.uniform(.72,1.1)
            for side in [-1,1]:
                reach=w*side*rng.uniform(.68,1.09)
                fall=h*(.04+f*.054)*rng.uniform(.65,1.17)
                poly([(cx,cy-.05*h),(cx+reach*.54,cy+fall*.42),(cx+reach,cy+fall*.72),
                      (cx+reach*.75,cy+fall*.89),(cx+reach*.88,cy+fall),(cx,cy+fall*.6)],col)
                if lit and side==-1 and rng.random()>.2:
                    line([(cx-.02*h,cy),(cx+reach*.54,cy+fall*.42),(cx+reach,cy+fall*.72)],(132,188,188,100),h*.005)
    for k,(start,col) in enumerate([(267,'#254957'),(308,'#183845'),(347,'#102c36')]):
        forest=terrain([(0,215),(510,start-82),(665,start-24),(756,start-3),(835,start+10),
                        (927,start+27),(1030,start+15),(1110,start+38),(1200,start+28),
                        (1330,start+2),(1410,start-22),(1500,start-16),(1600,start-89)],.52)
        ridge(forest,col)
        for i in range(1000):
            a=rng.uniform(0,1600);base=forest[int(a*2)]
            pine(a,base+3,rng.uniform(6,23)*(1+k*.22),col)
    # Snow on the near shore and a single cabin, repeated in the water below.
    waterline=387
    poly([(1150,386),(1200,371),(1240,368),(1280,361),(1360,359),(1430,351),(1600,340),(1600,395)],'#6f979c')
    poly([(1150,386),(1200,379),(1260,374),(1330,376),(1430,357),(1600,348),(1600,395)],'#244352')
    for a,h in [(1213,63),(1234,87),(1251,50),(1390,76),(1404,113),(1424,90),(1455,152),(1484,98)]:
        pine(a,366+rng.randint(-3,8),h,'#0b242c',True)
    for j in range(37):
        t=j/37
        dot(1300+27*t+9*sin(5*t),312-t*47,1.8+t*4,(201,222,217,round(22*(1-t))))
    poly([(1265,367),(1265,334),(1339,310),(1370,337),(1370,367)],'#38282a')
    poly([(1265,367),(1265,334),(1312,334),(1312,367)],'#1f2b34')
    for j in range(6):line([(1266,339+j*5),(1369,339+j*5)],(194,104,51,61),.6)
    poly([(1256,337),(1289,305),(1340,305),(1309,337)],'#82aab8')
    poly([(1256,337),(1289,305),(1340,305),(1329,315),(1283,315)],'#a6cbd1')
    poly([(1309,337),(1340,305),(1378,337)],'#4e322c')
    line([(1256,337),(1309,337),(1340,305),(1378,337)],'#d4e1d5',4)
    poly([(1295,314),(1295,303),(1306,303),(1306,318)],'#293540')
    line([(1294,302),(1307,302)],'#aecdd2',3)
    for a,b in [(1275,343),(1294,343),(1323,343),(1346,343),(1335,321)]:
        for j in range(22,4,-1):dot(a+5,b+6,j,(249,123,31,round((23-j)*1.5)))
        d.rectangle([pt(a,b),pt(a+10,b+12)],fill='#ffdf8f')
        line([(a+5,b),(a+5,b+12)],'#ab5421',1)
        line([(a,b+5),(a+10,b+5)],'#ab5421',1)
    line([(1220,370),(1290,367),(1320,368),(1372,367),(1406,360)],'#a4bec0',2)
    for i in range(84):
        a=rng.uniform(1190,1460);b=rng.uniform(374,387)
        line([(a,b),(a+rng.uniform(1,29),b)],(5,30,38,131),rng.uniform(.4,2))
    shore=waterline*2
    refl=np.asarray(img).astype('float32')
    waves=noise.normal(0,1,(H-shore,1))*np.linspace(.5,7,H-shore)[:,None]
    rx=(np.arange(W)+waves+np.sin(x*.18)*2).clip(0,W-1).astype('int')
    ry=(shore-1-np.arange(H-shore)[:,None]*.89 + 2.8*noise.normal(0,1,(H-shore,1))).clip(0,shore-1).astype('int')
    refl[shore:]=refl[ry,rx]*[.55,.57,.60]+[3,11,18]
    img=image(refl);d=ImageDraw.Draw(img,'RGBA')
    for i in range(1700):
        a=rng.uniform(640,1610);b=rng.uniform(387,500)
        line([(a,b),(a+rng.uniform(1,40),b)],(135,199,208,rng.randint(3,38)),rng.uniform(.35,1.05))
    for i in range(118):
        a=rng.gauss(1317,27);b=rng.uniform(396,475)
        line([(a,b),(a+rng.uniform(1,15),b)],(253,167,65,round((477-b)*rng.random()*1.9)),.75)
    poly([(0,100),(400,305),(675,348),(830,381),(922,409),(998,417),(735,444),(0,500)],'#0b212b')
    for i in range(218):
        a=rng.uniform(490,930);pine(a,380+(a-700)*.15,(950-a)*rng.uniform(.09,.5),'#0b212b')
    for a,h in [(680,181),(738,138),(778,104),(1499,194),(1530,249),(1576,323),(1600,225)]:
        pine(a,457 if a>1200 else 431,h,'#071820',True)
    poly([(0,371),(540,380),(768,413),(914,469),(1163,500),(0,500)],'#071820')
    poly([(1360,500),(1432,466),(1540,428),(1600,420),(1600,500)],'#071820')
    # Keep the wordmark legible over a deep ink field with a feathered horizon.
    fade=np.clip((x-494)/505,0,1)
    fade=.025+.975*fade*fade*(3-2*fade)
    base=palette(y,[(0,(10,23,36)), (280,(11,29,39)), (500,(7,21,29))])
    rgb=np.asarray(img)*fade[...,None]+base*(1-fade[...,None])
    rgb+=noise.normal(0,1.2,(H,W,1))
    img=image(rgb)
    d=ImageDraw.Draw(img,'RGBA')
    for i in range(140):
        a,b=rng.uniform(0,765),rng.uniform(0,500)
        if b<145 or b>350:dot(a,b,rng.choice([.4,.55,.8,1.]),(224,245,235,rng.randint(25,99)))
    return img


def cover():
    background=landscape()
    # Type is set from the bundled font, so the preview and the installer agree.
    cover=background.copy()
    mark=symbol(768,flat=True).resize((360,360),AA)
    cover.paste(mark,(132,320),mark)
    d=ImageDraw.Draw(cover)
    font=ImageFont.truetype(str(ASSETS/'Inter-Bold.ttf'),156)
    d.text((490,500),'DR1XXCode',font=font,anchor='lm',fill='#f2f7f7')
    cover.resize((1920,600),AA).save(ASSETS/'cover.png',optimize=True)
    # Windows setup uses its native title and subtitle over a wider crop.
    background.crop((0,142,3200,834)).resize((1440,312),AA).save(ASSETS/'setup-sky.png',optimize=True)


if __name__ == '__main__':
    icons()
    cover()
