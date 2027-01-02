const MAX_ARGS: usize = 1024;
const MAX_BULK_LEN: usize = MAX_ARGS * 1024;

const STAR_CHAR: u8 = b'*';
const DOLLAR_CHAR: u8 = b'$';

const CRLF: &[u8] = b"\r\n";

pub type Arg = Vec<u8>;
pub type Cmd = Vec<Arg>;

#[derive(Debug, PartialEq, Eq)]
pub struct Parsed {
    pub cmd: Cmd,
    pub consumed: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseErr {
    Incomplete,
    Malformed,
}

pub fn parse_input(buf: &[u8]) -> Result<Parsed, ParseErr> {
    let mut pos = 0;
    let expected_args = parse_header(buf, &mut pos, STAR_CHAR, MAX_ARGS)?;
    if expected_args < 1 {
        return Err(ParseErr::Malformed);
    }

    let mut strs = Vec::new();

    for _ in 0..expected_args {
        let expected_len = parse_header(buf, &mut pos, DOLLAR_CHAR, MAX_BULK_LEN)?;

        let data = match buf.get(pos..pos + expected_len) {
            Some(data) => data,
            None => return Err(ParseErr::Incomplete),
        };

        pos += expected_len;

        expect_bytes(buf, &mut pos, CRLF)?;

        strs.push(data.to_vec());
    }

    let val = Parsed {
        cmd: strs,
        consumed: pos,
    };
    Ok(val)
}

// input: `<prefix><data>\r\n`
// return: num
pub fn parse_header(
    buf: &[u8],
    pos: &mut usize,
    prefix: u8,
    max: usize,
) -> Result<usize, ParseErr> {
    expect_bytes(buf, pos, &[prefix])?;

    let mut val: usize = 0;
    let mut has_digit = false;

    while let Some(&b) = buf.get(*pos) {
        if !b.is_ascii_digit() {
            break;
        }

        // converting byte into uint
        val = val * 10 + usize::from(b - b'0');
        if val > max {
            return Err(ParseErr::Malformed);
        }

        has_digit = true;
        *pos += 1;
    }

    if !has_digit && *pos < buf.len() {
        return Err(ParseErr::Malformed);
    }

    expect_bytes(buf, pos, CRLF)?;

    return Ok(val);
}

fn expect_bytes(buf: &[u8], pos: &mut usize, expected: &[u8]) -> Result<(), ParseErr> {
    for &want in expected {
        match buf.get(*pos) {
            Some(&b) if b == want => *pos += 1,
            Some(_) => return Err(ParseErr::Malformed),
            None => return Err(ParseErr::Incomplete),
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_input() {
        let input = b"*1\r\n$3\r\nGET\r\n";
        let expected = Parsed {
            cmd: vec![b"GET".to_vec()],
            consumed: input.len(),
        };

        assert_eq!(parse_input(input), Ok(expected));
    }

    #[test]
    fn test_parse_input_spaced() {
        let input = b"*3\r\n$3\r\nSET\r\n$4\r\na1 b\r\n$3\r\nx 2\r\n";
        let expected = Parsed {
            cmd: vec![b"SET".to_vec(), b"a1 b".to_vec(), b"x 2".to_vec()],
            consumed: input.len(),
        };

        assert_eq!(parse_input(input), Ok(expected));
    }

    #[test]
    fn test_parse_input_incomplete() {
        let input = b"*1\r\n$3\r\nGET\r\n";

        for end in 0..input.len() {
            assert_eq!(parse_input(&input[..end]), Err(ParseErr::Incomplete));
        }
    }

    #[test]
    fn test_parse_input_malformed() {
        let inputs: [&[u8]; 7] = [
            b"GET\r\n",
            b"*\r\n",
            b"*-1\r\n",
            b"*1\r\nGET\r\n",
            b"*1\r\n$2\r\nGET\r\n",
            b"*99999999999999999999\r\n",
            b"*0\r\n",
        ];

        for input in inputs {
            assert_eq!(parse_input(input), Err(ParseErr::Malformed));
        }
    }

    #[test]
    fn test_parse_input_pipeline() {
        let input = b"*1\r\n$4\r\nPING\r\n*2\r\n$4\r\nECHO\r\n$2\r\nhi\r\n";

        let first = parse_input(input).unwrap();
        assert_eq!(first.cmd, vec![b"PING".to_vec()]);
        assert_eq!(first.consumed, 14);

        let second = parse_input(&input[first.consumed..]).unwrap();
        assert_eq!(second.cmd, vec![b"ECHO".to_vec(), b"hi".to_vec()]);
        assert_eq!(second.consumed, 22);

        assert_eq!(first.consumed + second.consumed, input.len());
    }

    #[test]
    fn test_parse_input_multi_digit() {
        let input = b"*10\r\n\
        $5\r\nRPUSH\r\n\
        $4\r\nlist\r\n\
        $10\r\n0123456789\r\n\
        $1\r\na\r\n\
        $1\r\nb\r\n\
        $1\r\nc\r\n\
        $1\r\nd\r\n\
        $1\r\ne\r\n\
        $1\r\nf\r\n\
        $1\r\ng\r\n";

        let args = [
            "RPUSH",
            "list",
            "0123456789",
            "a",
            "b",
            "c",
            "d",
            "e",
            "f",
            "g",
        ];
        let expected = Parsed {
            cmd: args.iter().map(|s| s.as_bytes().to_vec()).collect(),
            consumed: 92,
        };

        assert_eq!(input.len(), 92);
        assert_eq!(parse_input(input), Ok(expected));

        for end in 0..input.len() {
            assert_eq!(parse_input(&input[..end]), Err(ParseErr::Incomplete));
        }
    }
}
