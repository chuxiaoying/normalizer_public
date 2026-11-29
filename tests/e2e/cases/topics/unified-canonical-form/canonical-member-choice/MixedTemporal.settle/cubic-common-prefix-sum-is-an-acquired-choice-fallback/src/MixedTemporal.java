class MixedTemporal {
    static int settle(int[] options, int[] left, int[] right) {
        int weight;
        /* @normalizer-ir
           weight = sum from [0, min(length(right), length(left))) as i yield i * i * i
        */
        int selected;
        /* @normalizer-ir selected = choose from options else weight */
        return selected;
    }
}
