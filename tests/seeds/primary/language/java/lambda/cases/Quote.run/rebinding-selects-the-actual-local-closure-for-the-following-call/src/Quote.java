interface Fee {
    int charge(int units);
}

class Quote {
    static int run(boolean priority) {
        Fee selected = units -> units + 2;
        Fee expedited = units -> units + 5;
        if (priority) selected = expedited;
        return selected.charge(4);
    }
}
