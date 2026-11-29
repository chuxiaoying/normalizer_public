class VariableLoop {
    static int count() {
        int selected;
        /* @normalizer-ir selected = count from [0,5) as step where step.value IS NULL */
        return selected;
    }
}
