class VariableLoop {
    static int count() {
        int n;
        /* @normalizer-ir n = count from [0, 10) as i where i >= 6 and i <= 4 */
        return n;
    }
}
