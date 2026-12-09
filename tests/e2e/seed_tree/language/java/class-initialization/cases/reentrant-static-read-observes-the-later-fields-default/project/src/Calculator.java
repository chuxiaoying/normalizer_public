class Holder {
    static int first = readLater();
    static int later = 5;

    static int readLater() {
        return later;
    }
}

class Calculator {
    static int summarize() {
        return Holder.first * 10 + Holder.later;
    }
}
