import normalizer.intrinsics.N;
class Settlement {
    static int totalThroughClosingCredit(int[] credits) {
        int end;
        /* @normalizer-ir end = first from [0,N.length(credits)) as i
           where credits[i] == -91 yield 1 + i else N.length(credits) */
        int settled;
        /* @normalizer-ir settled = sum from [0,end) as j yield credits[j] */
        return settled;
    }
}
