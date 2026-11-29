import numpy as np, math, sys
from PIL import Image
w=h=160
pred={'shadow':40.85,'b2':46.90,'b3':41.06}
ok=True
for src in ("ref","gpu"):
    a=np.fromfile(f"faceon.{src}.f32",dtype=np.float32).reshape(h,w,8).astype(np.float64)
    code=a[...,3]; cap=code>=100; cnt=np.where(cap,0,code)
    # average over the 4 central-row/column radial lines in the +x direction
    res=[]
    for row in (h//2-1,h//2):
        c=cnt[row,w//2:]                    # pixel i has centre offset i+0.5 px
        first_escaped=np.argmax(c>=1)        # first pixel that is not captured
        first_one=np.argmax(c==1)
        sh=first_escaped                      # boundary between pixel (first_escaped-1) and first_escaped is at offset first_escaped
        b2=first_one
        res.append((sh,b2))
    sh=np.mean([r[0] for r in res]); b2=np.mean([r[1] for r in res])
    d_sh=abs(sh-pred['shadow']); d_b2=abs(b2-pred['b2'])
    sub=int((cnt[h//2-1:h//2+1, w//2:]>=3).any())
    print(f"[{src}] shadow edge at {sh:.2f} px (predicted {pred['shadow']:.2f}, diff {d_sh:.2f})   count 2->1 edge at {b2:.2f} px (predicted {pred['b2']:.2f}, diff {d_b2:.2f})   first-lensed-ring width {b2-sh:.2f} px (predicted {pred['b2']-pred['shadow']:.2f})   pixels with 3+ crossings on the axis lines: {sub} (sliver is {pred['b3']-pred['shadow']:.2f} px wide)")
    ok &= (d_sh<=1.0 and d_b2<=1.0)
print("CHECK T8_image_orders", "PASS" if ok else "FAIL", "edges within 1 px of the reference bisection (ref and gpu)")
