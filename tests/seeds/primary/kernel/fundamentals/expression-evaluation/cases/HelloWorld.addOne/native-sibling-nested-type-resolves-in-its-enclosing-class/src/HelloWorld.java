class HelloWorld {
    static class Cell {
        final int value;
        Cell(int value) { this.value = value; }
    }
    static class Handler {
        static int read(int value) {
            Cell cell = new Cell(value);
            return cell.value + 3;
        }
    }
    static int addOne(int value) {
        return Handler.read(value);
    }
}
