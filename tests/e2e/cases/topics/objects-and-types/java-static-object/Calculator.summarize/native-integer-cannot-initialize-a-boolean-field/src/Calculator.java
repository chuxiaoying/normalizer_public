class Amount {
    boolean ready = 1;
}

class Calculator {
    static boolean summarize() {
        return new Amount().ready;
    }
}
