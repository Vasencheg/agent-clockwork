"""A clock for the terminal. It tells the time, but it does not strike yet."""

import sys
from datetime import datetime

HOURS = (
    "twelve", "one", "two", "three", "four", "five",
    "six", "seven", "eight", "nine", "ten", "eleven",
)


def in_words(hour, minute):
    """Say a time as people do: 15:45 is a quarter to four."""
    if minute > 30:
        hour, minute, side = hour + 1, 60 - minute, "to"
    else:
        side = "past"
    name = HOURS[hour % 12]
    if minute == 0:
        return f"{name} o'clock"
    if minute == 30:
        return f"half past {name}"
    if minute == 15:
        return f"a quarter {side} {name}"
    unit = "minute" if minute == 1 else "minutes"
    return f"{minute} {unit} {side} {name}"


def main(arguments):
    """Print the time now, or the one that was typed as HH:MM."""
    if arguments:
        time = datetime.strptime(arguments[0], "%H:%M")
    else:
        time = datetime.now()
    print(f"It is {in_words(time.hour, time.minute)}.")


if __name__ == "__main__":
    main(sys.argv[1:])
