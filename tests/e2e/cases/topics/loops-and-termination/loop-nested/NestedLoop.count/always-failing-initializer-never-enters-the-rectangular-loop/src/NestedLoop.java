class NestedLoop {
    static int count(int divisor) {
        int total = 6 / (divisor - divisor);
        int rows = 2;
        int columns = 3;
        for (int row = 0; row < rows; row++) {
            for (int column = 0; column < columns; column++) total = total + 1;
        }
        return total;
    }
}
