"""Disjoint half-open ranges. No positive parent can hide a deeper zero child."""
from collections import defaultdict

def union(intervals):
    result=[]
    for a,b in sorted(set(intervals)):
        if a>=b:continue
        if result and result[-1][1]>=a: result[-1]=(result[-1][0],max(result[-1][1],b))
        else:result.append((a,b))
    return result

def effective(profile):
    cuts=defaultdict(lambda:[[],[]])
    for idx,(a,b,hit) in enumerate(profile):
        if a<b:
            cuts[a][0].append(idx);cuts[b][1].append(idx)
    live=set();prev=None
    for x,(starts,ends) in sorted(cuts.items()):
        if prev is not None and live and profile[max(live)][2]:yield prev,x
        live.difference_update(ends);live.update(starts);prev=x

def subtract(a,b):
    """a ∖ b, where both inputs are disjoint ordered lists."""
    j=0
    for lo,hi in a:
        while j<len(b) and b[j][1]<=lo:j+=1
        k=j
        while k<len(b) and b[k][0]<hi:
            l,r=b[k]
            if lo<l:yield lo,min(l,hi)
            lo=max(lo,r)
            if lo>=hi:break
            k+=1
        if lo<hi:yield lo,hi

def common(a,b):
    i=j=0
    while i<len(a) and j<len(b):
        l,r=a[i];x,y=b[j]
        if max(l,x)<min(r,y):yield max(l,x),min(r,y)
        if r<=y:i+=1
        if y<=r:j+=1

def split_by(segments, cuts):
    for lo,hi in segments:
        edges=[lo,*(x for x in cuts if lo<x<hi),hi]
        yield from zip(edges,edges[1:])
