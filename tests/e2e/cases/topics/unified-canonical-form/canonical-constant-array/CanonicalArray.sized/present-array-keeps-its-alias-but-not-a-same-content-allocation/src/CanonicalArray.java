class CanonicalArray {
    static int sized() {
        int[] values = {12};
        int[] alias = values;
        int[] separate = {12};
        if (null != values && values != separate && values == alias) {
            return values[0];
        }
        return 0;
    }
}
