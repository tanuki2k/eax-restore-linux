import base64,io,os
from PIL import Image
home=os.path.expanduser('~'); c=home+'/.local/share/eax-restore-linux/covers/'
def img(n,w):
    im=Image.open(c+n+'-steamgriddb-steam-480.jpg').convert('RGB'); im.thumbnail((w,w*2)); b=io.BytesIO(); im.save(b,'JPEG',quality=82)
    return 'data:image/jpeg;base64,'+base64.b64encode(b.getvalue()).decode()
def font(n): return 'data:font/ttf;base64,'+base64.b64encode(open(home+f'/git/eax-restore-linux/gui-native/ui/fonts/IBMPlexSans-{n}.ttf','rb').read()).decode()
s=open('template.html').read()
import json,glob
def thumb(i):
    im=Image.open(f'{c}cover-steamgriddb-steam-{i}.jpg').convert('RGB'); im.thumbnail((200,300)); o=io.BytesIO(); im.save(o,'JPEG',quality=80)
    return 'data:image/jpeg;base64,'+base64.b64encode(o.getvalue()).decode()
names={}
for f in glob.glob(home+'/git/eax-restore-linux/data/games/*.json'):
    g=json.load(open(f)); i=str(g.get('stores',{}).get('steam',{}).get('id',''))
    if i!='480' and os.path.exists(f'{c}cover-steamgriddb-steam-{i}.jpg'): names[g['name']]=i
s=s.replace('__LIB__',json.dumps([[n,thumb(i)] for n,i in sorted(names.items())[:11]]))
for k,v in {'__F400__':font('Regular'),'__F500__':font('Medium'),'__F600__':font('SemiBold'),'__COVER__':img('cover',320),'__HERO__':img('hero',1100)}.items(): s=s.replace(k,v)
im=Image.open(c+'cover-steam-38460.jpg').convert('RGB'); im.thumbnail((320,640)); o=io.BytesIO(); im.save(o,'JPEG',quality=82)
s=s.replace('__COVER2__','data:image/jpeg;base64,'+base64.b64encode(o.getvalue()).decode())
for tag,i in (('__COVERSS2__','238210'),('__COVERHL__','70')):
    p=f'{c}cover-steamgriddb-steam-{i}.jpg'
    im=Image.open(p if os.path.exists(p) else f'{c}cover-steam-{i}.jpg').convert('RGB'); im.thumbnail((320,640)); o=io.BytesIO(); im.save(o,'JPEG',quality=82)
    s=s.replace(tag,'data:image/jpeg;base64,'+base64.b64encode(o.getvalue()).decode())
# the extra mock profiles are read straight from their database files
def profile(n): return json.load(open(home+f'/git/eax-restore-linux/data/games/{n}.json'))
s=s.replace('__MORE__',json.dumps({k:profile(n) for k,n in (('ss2','system-shock-2'),('hl','half-life'),('sparse','mdk2'),('ds9','star-trek-deep-space-nine-the-fallen'))}))
im=Image.open(c+'hero-steam-238210.jpg').convert('RGB'); im.thumbnail((1100,700)); o=io.BytesIO(); im.save(o,'JPEG',quality=82)
s=s.replace('__HEROSS2__','data:image/jpeg;base64,'+base64.b64encode(o.getvalue()).decode())
open('spacewar-setup.html','w').write(s)
