class Counter {
    int position;
}

class Tariff {
    final int weight = 4;
}
class SmallLoop {
    static int total(boolean highSeed) {
        Counter counter = new Counter();
        Tariff tariff = new Tariff();
        int sum = highSeed ? 10 : 1;
        for (counter.position = 0; counter.position < 3; counter.position++) {
            sum += tariff.weight + counter.position;
        }
        return sum;
    }
}
