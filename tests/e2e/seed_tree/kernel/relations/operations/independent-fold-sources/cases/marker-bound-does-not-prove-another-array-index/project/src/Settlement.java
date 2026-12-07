import normalizer.intrinsics.N;
class Settlement {
    static int totalBeforeStop(int[] markers, int[] credits) {
        int end;
        /* @normalizer-ir end = first from [0,N.length(markers)) as i
           where markers[i] == 0 yield i else N.length(markers) */
        int settled;
        /* @normalizer-ir settled = sum from [0,end) as j yield credits[j] */
        return settled;
    }
}
