class Order {
    static int total(int value, int a, int b, int adjustment) {
        int selected = value % 3 == 1 ? a : b;
        return selected - adjustment;
    }
}
