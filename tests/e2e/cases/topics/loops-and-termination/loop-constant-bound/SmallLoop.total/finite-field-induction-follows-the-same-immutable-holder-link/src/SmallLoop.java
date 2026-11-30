class Counter { int position; }
class Holder {
    final Counter counter;
    Holder(Counter counter) { this.counter = counter; }
}
class SmallLoop {
    static int total(boolean doubleSeed) {
        Holder holder = new Holder(new Counter());
        int total = doubleSeed ? 12 : 6;
        for (holder.counter.position = 0; holder.counter.position < 3; holder.counter.position++) {
            total += holder.counter.position * 3;
        }
        return total;
    }
}
