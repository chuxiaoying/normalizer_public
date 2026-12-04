class Bound {
    static boolean safe(int width, int depth) {
        int area = width * depth;
        return area < area;
    }
}
