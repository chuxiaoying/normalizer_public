class Rate {
    static int quote(int[] options, int backup, boolean enabled, int a, int b) {
        int picked;
        /* @normalizer-ir picked = choose from options else backup */
        return ((enabled ? a : b) + picked) * ((!enabled ? b : a) - picked);
    }
}
