class CanonicalArray {
    static boolean digits(boolean first) {
        int[] array = {7};
        int[] alias = array;
        int[] selected = first ? array : alias;
        return selected == array;
    }
}
