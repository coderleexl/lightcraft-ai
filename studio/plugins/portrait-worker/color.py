"""OKLab with sRGB transfer, on bounded face crops in RGB order."""
import numpy as np

LMS = np.array([[.4122214708,.5363325363,.0514459929],[.2119034982,.6806995451,.1073969566],[.0883024619,.2817188376,.6299787005]],np.float32)
LAB = np.array([[.2104542553,.793617785,-.0040720468],[1.9779984951,-2.428592205,.4505937099],[.0259040371,.7827717662,-.808675766]],np.float32)
INV_LMS = np.linalg.inv(LMS)
INV_LAB = np.linalg.inv(LAB)


def to_lab(rgb):
    linear = np.where(rgb<=.04045,rgb/12.92,((rgb+.055)/1.055)**2.4)
    return np.cbrt(linear@LMS.T)@LAB.T


def to_rgb(lab):
    linear = np.clip((lab@INV_LAB.T)**3@INV_LMS.T,0,1)
    return np.where(linear<=.0031308,12.92*linear,1.055*linear**(1/2.4)-.055)


def grade(bgr, skin, neck, p):
    lab = to_lab(bgr[:,:,::-1])
    face = skin>.85
    throat = neck>.85
    before = after = None
    def median(area):
        return np.median(lab[area],axis=0)
    if face.sum()>32 and throat.sum()>32:
        difference = median(face)-median(throat)
        before = float(100*np.linalg.norm(difference))
        if p["unify"]:
            correction=np.clip(difference,[-.10,-.07,-.07],[.10,.07,.07])*[.4,.85,.85]
            lab += neck[:,:,None]*correction
    weight=np.maximum(skin,neck)
    lab[:,:,0] += weight*.085*(p["light"]/100)*(1-lab[:,:,0]**2)
    # Reduce chromatic outliers relative to this subject's own skin colour.
    if p["clean_color"] and face.any():
        centre=median(face)[1:]
        diff=lab[:,:,1:]-centre
        outlier=np.clip((np.linalg.norm(diff,axis=2)-.012)/.04,0,1)
        lab[:,:,1:] -= diff*(.75*p["clean_color"]/100*weight*outlier)[:,:,None]
    if p["tint"]:
        amount=weight*p["tint"]/50
        hue=np.arctan2(lab[:,:,2],lab[:,:,1])-.19*amount
        chroma=np.hypot(lab[:,:,1],lab[:,:,2])*(1+.08*amount)
        lab[:,:,1]=chroma*np.cos(hue)
        lab[:,:,2]=chroma*np.sin(hue)
    if before is not None:
        after=float(100*np.linalg.norm(median(face)-median(throat)))
    return to_rgb(lab)[:,:,::-1], before, after
