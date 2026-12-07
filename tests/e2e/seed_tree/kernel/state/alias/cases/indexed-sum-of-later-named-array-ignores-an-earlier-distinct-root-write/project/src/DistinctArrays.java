import normalizer.intrinsics.N;

class DistinctArrays {
    static int run(int[] a, int[] b) {
        if (a == b) return 0;
        a[0] = 12;
        int total;
        /* @normalizer-ir total = sum from [0, N.length(b)) as i yield b[i] */
        return total;
    }
}
