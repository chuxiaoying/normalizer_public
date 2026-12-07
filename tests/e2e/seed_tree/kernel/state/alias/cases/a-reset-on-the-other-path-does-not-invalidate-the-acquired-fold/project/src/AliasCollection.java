import normalizer.intrinsics.N;

class AliasCollection {
    static int total(int[] values, boolean resetFirst) {
        if (values.length == 0) return 0;
        if (resetFirst) {
            values[0] = 4;
            return values[0];
        }
        int observed;
        /* @normalizer-ir observed = sum from [0, N.length(values)) as i yield values[i] */
        return observed;
    }
}
