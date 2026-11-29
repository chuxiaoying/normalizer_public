class SmallLoop {
    static long total(long value) {
        long answer = value;
        int i = 9;
        while (i >= 2) {
            answer += i;
            i -= 2;
        }
        return answer + i;
    }
}
