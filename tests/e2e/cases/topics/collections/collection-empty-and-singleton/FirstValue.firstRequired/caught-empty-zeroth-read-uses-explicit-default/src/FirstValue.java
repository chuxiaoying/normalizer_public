class FirstValue {
    static int firstRequired(int[] values) {
        if (values.length == 0) {
            try {
                return values[0];
            } catch (ArrayIndexOutOfBoundsException empty) {
                return 13;
            }
        }
        return values[0];
    }
}
