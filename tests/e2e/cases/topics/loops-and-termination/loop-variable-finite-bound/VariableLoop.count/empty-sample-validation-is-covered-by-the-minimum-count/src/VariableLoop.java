class VariableLoop {
    static boolean count(int[] samples) {
        int received;
        /* @normalizer-ir received = count from [0, length(samples)) */
        boolean underMinimum = received < 3;
        boolean noSamples = samples.length == 0;
        return underMinimum || noSamples;
    }
}
