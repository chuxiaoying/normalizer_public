class Rate {
    static int quote(int[] options, int backup, boolean enabled, int a, int b) {
        int picked;
        /* @normalizer-ir picked = choose from options else backup */
        int selected = enabled ? a : b;
        return (selected + picked) * (selected - picked);
    }
}
