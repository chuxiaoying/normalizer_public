class Container {
    static class Cell {
        static int score(int value) { return value + 4; }
    }
}
class HelloWorld {
    static int addOne(int value) {
        return Container.Cell.score(value);
    }
}
