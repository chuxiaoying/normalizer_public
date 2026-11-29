class VariableLoop {
    static int count() {
        int selected;
        /* @normalizer-ir selected = count from [0,step) as step where step >= 2 */
        return selected;
    }
}
