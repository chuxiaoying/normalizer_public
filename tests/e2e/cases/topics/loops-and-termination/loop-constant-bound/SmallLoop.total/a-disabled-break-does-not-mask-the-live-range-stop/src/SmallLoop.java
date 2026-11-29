class SmallLoop {
    static long total(long value) {
        long answer = value;
        for (var i = 9L; i >= 2L; i -= 2L) {
            if (false) break;
            if (i < 7L && i >= 4L) break;
            answer += i;
        }
        return answer;
    }
}
