class SmallLoop {
    static long check(int i, boolean stop) {
        if (i == 2 && stop) throw new IllegalArgumentException();
        return i;
    }

    static long total(long value, boolean stop) {
        long answer = value;
        int i = 0;
        while (i < 5) {
            answer += check(i, stop);
            i += 2;
        }
        return answer;
    }
}
