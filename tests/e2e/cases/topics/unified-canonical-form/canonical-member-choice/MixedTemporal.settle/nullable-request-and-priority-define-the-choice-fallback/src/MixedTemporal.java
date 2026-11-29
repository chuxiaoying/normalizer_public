import normalizer.intrinsics.N;

class MixedTemporal {
    static int settle(int[] options, @N.Nullable String memo, boolean rush) {
        int backup = memo == null && rush ? 7 : 3;
        int selected;
        /* @normalizer-ir selected = choose from options else backup */
        return selected;
    }
}
