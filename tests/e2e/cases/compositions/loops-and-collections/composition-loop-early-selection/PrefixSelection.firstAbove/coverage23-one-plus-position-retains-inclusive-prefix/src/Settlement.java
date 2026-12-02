class Settlement {
    static int totalThroughClosingCredit(int[] credits) {
        int end;
        /* @normalizer-ir end = first from [0,length(credits)) as i
           where credits[i] == -91 yield 1 + i else length(credits) */
        int settled;
        /* @normalizer-ir settled = sum from [0,end) as j yield credits[j] */
        return settled;
    }
}
