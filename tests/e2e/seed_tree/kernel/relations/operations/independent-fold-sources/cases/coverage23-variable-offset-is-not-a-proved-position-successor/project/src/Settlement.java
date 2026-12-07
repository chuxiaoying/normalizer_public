import normalizer.intrinsics.N;
class Settlement {
    static int totalThroughClosingCredit(int[] credits, int padding) {
        int end;
        /* @normalizer-ir end = first from [0,N.length(credits)) as i
           where credits[i] == -7 yield i + padding else N.length(credits) */
        int settled;
        /* @normalizer-ir settled = sum from [0,end) as j yield credits[j] */
        return settled;
    }
}
