class SmallLoop {
    static long total(long value) {
        long answer = value;
        int i = 9;
        do {
            answer += i;
            i += 3;
        } while (i < 8);
        return answer + i;
    }
}
