class VariableLoop {
    static int count(boolean cancelled) {
        int limit = cancelled ? -2 : 3;
        int slots;
        /* @normalizer-ir slots = count from [0, limit) */
        return slots;
    }
}
