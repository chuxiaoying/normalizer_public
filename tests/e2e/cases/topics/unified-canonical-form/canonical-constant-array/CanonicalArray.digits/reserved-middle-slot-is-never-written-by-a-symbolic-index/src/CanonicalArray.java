class CanonicalArray {
    static int digits(int index, int next) {
        int[] lanes = {4, 7, 10};
        if (index < 0 || index >= lanes.length || index == 1) return lanes[0];
        lanes[index] = next;
        return lanes[0];
    }
}
