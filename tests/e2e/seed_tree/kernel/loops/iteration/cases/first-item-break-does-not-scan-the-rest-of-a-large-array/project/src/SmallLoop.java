class SmallLoop {
    static int total() {
        int[] quantities = new int[1000001];
        quantities[0] = 3;
        int first = -1;
        for (int quantity : quantities) {
            first = quantity;
            break;
        }
        return first;
    }
}
