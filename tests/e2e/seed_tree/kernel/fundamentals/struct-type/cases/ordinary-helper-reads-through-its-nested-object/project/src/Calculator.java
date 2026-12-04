class Calculator {
    static int summarize(int value) {
        Amount amount = new Amount(new Box(value + 4));
        return amount.read();
    }
}

final class Box {
    final int score;
    Box(int score) { this.score = score; }
}

class Amount {
    final Box item;
    Amount(Box item) { this.item = item; }
    int read() {
        return item.score;
    }
}
