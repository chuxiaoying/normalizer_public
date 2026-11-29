class OptionalText {
    static boolean isMissing(int[] values, String text) {
        return (values[-1] > 0 ? text : null) == null;
    }
}
